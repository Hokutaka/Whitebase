//! Check batched integer results first, then time complete, prepared kernel calls.
mod saved;

use cerune_lang::{
    codegen::compute::{Backend, Device, Kernel, Options, Run},
    compile_source_to_ir,
    embedding::{HostType, HostValue, ResolvedFunction, invoke_function},
    mir::{self, ssa},
    source::SourceMap,
    types::IntegerType,
};
use serde_json::{Value, json};
use std::{error::Error, time::Instant};
use whitebase_core::BackendKind;
use whitebase_runner::RunnerConfig;

const SOURCE: &str = include_str!("../../../backend/integration/contrast.ceru");
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn run(kernel: &Kernel<'_>, cols: &[Vec<Value>], backend: Backend<'_>, workers: usize) -> Run {
    kernel.run(
        cols,
        &Options {
            backend,
            workers,
            ..Options::default()
        },
    )
}

fn input(n: usize) -> ([Vec<Value>; 2], Vec<Value>) {
    let mut cols = [Vec::with_capacity(n), Vec::with_capacity(n)];
    let mut expected = Vec::with_capacity(n);
    for i in 0..n as i32 {
        let (pixel, average) = ((71 * i + 11) % 256, (43 * i + 59) % 256);
        cols[0].push(pixel.into());
        cols[1].push(average.into());
        expected.push((pixel - average).into());
    }
    (cols, expected)
}

// Each scalar call is independent, so visit every lane even after an overflow.
// Run the good batch again with the same handles to detect stale failure state.
fn check_saved(
    functions: &[(BackendKind, ResolvedFunction)],
    cols: &[Vec<Value>; 2],
    bad: &[Vec<Value>; 2],
    fault: &Value,
) -> Result<()> {
    let origin = &fault["origin"];
    for (route, function) in functions {
        for [pixels, averages] in [cols, bad, cols] {
            for (lane, (p, a)) in pixels.iter().zip(averages).enumerate() {
                let pixel = i32::try_from(p.as_i64().ok_or("invalid pixel")?)?;
                let average = i32::try_from(a.as_i64().ok_or("invalid average")?)?;
                let actual =
                    invoke_function(function, &[HostValue::I32(pixel), HostValue::I32(average)]);
                let matches = match (&actual, pixel.checked_sub(average)) {
                    (Ok(result), Some(value)) => {
                        result.return_value() == Some(&HostValue::I32(value))
                            && result.output().is_empty()
                    }
                    (Err(error), None) => {
                        error.output().is_empty()
                            && error.runtime_failure().is_some_and(|f| {
                                fault["reason"] == f.code.name()
                                    && origin["node"] == f.node_id.0
                                    && origin["source"] == f.span.source_id().index()
                                    && origin["start"] == f.span.start()
                                    && origin["end"] == f.span.end()
                            })
                    }
                    _ => false,
                };
                if !matches {
                    return Err(format!(
                        "{} image mismatch at lane {lane}: {pixel} - {average} returned {actual:?}",
                        route.display_name()
                    )
                    .into());
                }
            }
        }
    }
    Ok(())
}

fn check(
    ssa: &ssa::Program,
    original: &Kernel<'_>,
    device: Option<Device<'_>>,
    functions: &[(BackendKind, ResolvedFunction)],
) -> Result<()> {
    // Straddle both the four-wide SIMD group and the 64-wide GPU workgroup.
    let (cols, expected) = input(67);
    let mut bad = cols.clone();
    for (i, pixel, average) in [
        (3, i32::MIN, 1),
        (4, i32::MAX, -1),
        (64, i32::MIN, 1),
        (66, i32::MAX, -1),
    ] {
        bad[0][i] = pixel.into();
        bad[1][i] = average.into();
    }
    let reference = run(original, &bad, Backend::Cpu, 1);
    let stop = &reference.report["stop"];
    let start = SOURCE.find("pixel - average").unwrap();
    if reference.output.is_ok()
        || stop["lane"] != 3
        || stop["fault"]["reason"] != "integer-overflow"
        || stop["fault"]["origin"]["start"] != start
        || stop["fault"]["origin"]["end"] != start + "pixel - average".len()
    {
        return Err(format!("unexpected reference failure at {stop}").into());
    }
    let mut routes = vec![
        (Backend::Cpu, 1),
        (Backend::Cpu, 4),
        (Backend::Simd, 1),
        (Backend::CompareSimd, 1),
    ];
    if let Some(d) = device {
        routes.extend([(Backend::Gpu(d), 1), (Backend::Compare(d), 1)]);
    }
    let check_kernel =
        |kernel: &Kernel<'_>| check_routes(kernel, &routes, &cols, &bad, &expected, &reference);
    check_kernel(original)?;
    eprintln!("original SSA OK");
    check_saved(functions, &cols, &bad, &stop["fault"])?;
    eprintln!("{} saved contrast routes OK", functions.len());
    for pass in ssa::Pass::ALL {
        let kernel = Kernel::compile_with_pass(ssa, "contrast", Some(pass))?;
        check_kernel(&kernel)?;
        eprintln!("{} OK", pass.name());
    }
    Ok(())
}

fn check_routes(
    kernel: &Kernel<'_>,
    routes: &[(Backend<'_>, usize)],
    cols: &[Vec<Value>],
    bad: &[Vec<Value>],
    expected: &[Value],
    reference: &Run,
) -> Result<()> {
    let stop = &reference.report["stop"];
    for &(backend, workers) in routes {
        let verify = |ok: Run, failed: Run| -> Result<()> {
            if ok.output? != expected {
                return Err(format!("{backend:?} pixel difference mismatch").into());
            }

            if failed.output != reference.output
                || failed.report["stop"] != *stop
                || failed.report["failures_total"] != 4
            {
                return Err(format!(
                    "{backend:?} failed at {} with {:?}",
                    failed.report["stop"],
                    failed.output.err()
                )
                .into());
            }
            if matches!(backend, Backend::Compare(_) | Backend::CompareSimd)
                && [ok.report, failed.report]
                    .iter()
                    .any(|r| r["comparison"]["exact"] != 67)
            {
                return Err(format!("{backend:?} incomplete comparison").into());
            }
            Ok(())
        };
        verify(
            run(kernel, cols, backend, workers),
            run(kernel, bad, backend, workers),
        )?;
        if matches!(backend, Backend::Gpu(_) | Backend::Compare(_)) {
            let mut prepared = kernel.prepare_gpu(Options {
                backend,
                workers,
                ..Options::default()
            })?;
            let failed = prepared.run(bad);
            let ok = prepared.run(cols);
            if ok.report.get("stop").is_some()
                || ok.report["setup_ns"] != 0
                || ok.report["prepared_setup_ns"] != json!(prepared.setup_ns())
            {
                return Err("stale GPU fault or inconsistent preparation record".into());
            }
            verify(ok, failed)?;
        }
    }
    Ok(())
}

// Durations come from the stages in compute.json. Host time covers the entire
// call, including column validation, packing, setup, execution and result decoding.
fn measure(kernel: &Kernel<'_>, device: Option<Device<'_>>) -> Result<()> {
    let cfg = RunnerConfig::default();
    let (cols, expected) = input(65_539);
    let mut routes = vec![
        ("cpu", Backend::Cpu, 1),
        ("cpu-4", Backend::Cpu, 4),
        ("simd", Backend::Simd, 1),
    ];
    let mut prepared = if let Some(d) = device {
        routes.push(("gpu", Backend::Gpu(d), 1));
        routes.push(("prepared-gpu", Backend::Gpu(d), 1));
        Some(kernel.prepare_gpu(Options {
            backend: Backend::Gpu(d),
            ..Options::default()
        })?)
    } else {
        None
    };
    let mut gpu = None;
    for round in 0..cfg.warmup_iterations + cfg.measured_iterations {
        for &(name, backend, workers) in &routes {
            let start = Instant::now();
            let Run { report, output } = if name == "prepared-gpu" {
                prepared
                    .as_mut()
                    .ok_or("missing prepared device")?
                    .run(&cols)
            } else {
                run(kernel, &cols, backend, workers)
            };
            let elapsed = start.elapsed().as_nanos();
            if output? != expected {
                return Err(format!("{name} timing result mismatch").into());
            }
            let stage = match backend {
                Backend::Gpu(_) => {
                    let actual = report["device"].clone();
                    if actual["shader_sha256"].as_str().is_none()
                        || gpu.get_or_insert(actual.clone()) != &actual
                    {
                        return Err("missing or changed GPU or shader".into());
                    }
                    "compute_ns"
                }
                Backend::Simd => "simd_ns",
                _ => "cpu_ns",
            };
            if round < cfg.warmup_iterations {
                continue;
            }
            let ns = report[stage].as_u64().ok_or("missing stage time")?;
            if ns == 0 || elapsed == 0 {
                return Err("too fast to measure".into());
            }
            let mut sample = json!({"route":name,"iteration":round-cfg.warmup_iterations+1,"positions":expected.len(),"call_ns":elapsed,"stage_ns":ns});
            if matches!(backend, Backend::Gpu(_)) {
                if name == "prepared-gpu" {
                    sample["prepared_setup_ns"] = report["prepared_setup_ns"].clone();
                    if report["setup_ns"] != 0 || !sample["prepared_setup_ns"].is_u64() {
                        return Err("unaccounted GPU setup".into());
                    }
                }
                for key in ["device", "setup_ns", "pack_ns", "upload_ns", "read_ns"] {
                    if report[key].is_null() {
                        return Err(format!("missing {key}").into());
                    }
                    sample[key] = report[key].clone();
                }
            }
            println!("{sample}");
        }
        routes.rotate_left(1);
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (only_check, args) = match args.first().map(String::as_str) {
        Some("--check") => (true, &args[1..]),
        _ => (false, args.as_slice()),
    };
    let device = match args {
        [] => None,
        [api, kind]
            if matches!(api.as_str(), "dx12" | "vulkan" | "metal")
                && matches!(kind.as_str(), "hardware" | "software") =>
        {
            Some(Device {
                api,
                software: kind == "software",
            })
        }
        _ => {
            return Err(
                "usage: cerune_columns [--check] [dx12|vulkan|metal hardware|software]".into(),
            );
        }
    };
    let mut sources = SourceMap::new();
    let id = sources.add("contrast.ceru", SOURCE);
    let source = sources.get(id).ok_or("missing contrast source")?;
    let hir = compile_source_to_ir(source).map_err(|d| d.message().to_owned())?;
    let functions = saved::binary(
        &hir,
        source,
        "contrast",
        HostType::Integer(IntegerType::I32),
    )?;
    let mir = mir::lower(&hir).map_err(|e| format!("{e:?}"))?;
    let ssa = ssa::construct(&mir).map_err(|e| format!("{e:?}"))?;
    let original = Kernel::compile(&ssa, "contrast", false)?;
    check(&ssa, &original, device, &functions)?;
    drop(functions);
    if only_check {
        return Ok(());
    }
    measure(&original, device)
}
