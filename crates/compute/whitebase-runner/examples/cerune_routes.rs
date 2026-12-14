//! Check each Cerune addition before reporting its prepared host-call timing.
use cerune_lang::embedding::{HostType, HostValue, IrRoute, ResolvedFunction, invoke_function};
use std::error::Error;
use whitebase_core::BackendKind::{self, *};
use whitebase_runner::{
    BackendRunStatus, Runner, RunnerConfig, ScalarF64BackendStatus, TimingMeasurement,
};

const ROUTES: &[BackendKind] = &[
    CeruneHir,
    CeruneMir,
    CeruneSsa,
    CeruneSsaConstFoldV1,
    CeruneSsaCopyElimV1,
    CeruneSsaSccpV1,
    CeruneSsaLicmV1,
    CeruneVm,
    CeruneC,
    CeruneLlvm,
    CeruneQbe,
    CeruneWat,
    CeruneAsm,
    CeruneAsmSsa,
    CeruneAsmSsaConstFoldV1,
    CeruneAsmSsaCopyElimV1,
    CeruneAsmSsaSccpV1,
    CeruneAsmSsaLicmV1,
    CeruneAsmMirReuse,
    CeruneAsmSsaReuse,
    CeruneAsmSsaConstFoldV1Reuse,
    CeruneAsmSsaCopyElimV1Reuse,
    CeruneAsmSsaSccpV1Reuse,
    CeruneAsmSsaLicmV1Reuse,
    CeruneNative,
    CeruneNativeSsa,
    CeruneNativeSsaConstFoldV1,
    CeruneNativeSsaCopyElimV1,
    CeruneNativeSsaSccpV1,
    CeruneNativeSsaLicmV1,
    CeruneNativeMirReuse,
    CeruneNativeSsaReuse,
    CeruneNativeSsaConstFoldV1Reuse,
    CeruneNativeSsaCopyElimV1Reuse,
    CeruneNativeSsaSccpV1Reuse,
    CeruneNativeSsaLicmV1Reuse,
];

// Image loading is another way to prepare the same executors. Check it
// before the timing loop, using Whitebase's existing addition source.
fn saved_additions() -> Result<Vec<(BackendKind, ResolvedFunction)>, Box<dyn Error>> {
    use cerune_lang::{compile_source_to_ir, ir::image, source::SourceMap};
    let mut sources = SourceMap::new();
    let id = sources.add(
        "add_scalar_f64.ceru",
        include_str!("../../../backend/integration/add_scalar_f64.ceru"),
    );
    let source = sources.get(id).ok_or("missing addition source")?;
    let program = compile_source_to_ir(source).map_err(|d| d.message().to_owned())?;
    let depth = std::num::NonZeroU32::MIN;
    let hir = image::load_ir(image::save_ir(&program, source, depth)?.as_slice())?;
    let vm = image::load_vm(image::save_vm(&program, source, depth)?.as_slice())?;
    let mut saved = vec![(
        CeruneVm,
        vm.resolve_function("add")
            .map_err(|err| format!("VM image: {err:?}"))?,
    )];
    for (backend, route) in [
        (CeruneHir, IrRoute::Hir),
        (CeruneMir, IrRoute::Mir),
        (CeruneSsa, IrRoute::Ssa),
        (CeruneSsaConstFoldV1, IrRoute::SsaConstFoldV1),
        (CeruneSsaCopyElimV1, IrRoute::SsaCopyElimV1),
        (CeruneSsaSccpV1, IrRoute::SsaSccpV1),
        (CeruneSsaLicmV1, IrRoute::SsaLicmV1),
    ] {
        let f = hir
            .resolve_function("add", route)
            .map_err(|err| format!("{route:?} from IR image: {err:?}"))?;
        saved.push((backend, f));
    }
    for (route, function) in &saved {
        if function.parameter_types() != [HostType::F64; 2]
            || function.return_type() != Some(HostType::F64)
            || function.call_depth_limit() != Some(depth)
        {
            return Err(format!(
                "{} image changed add(f64, f64) -> f64 or depth 1",
                route.display_name()
            )
            .into());
        }
    }
    Ok(saved)
}

fn main() -> Result<(), Box<dyn Error>> {
    let runner = Runner::new();
    let reference = CeruneVm;
    let saved = saved_additions()?;
    let mut failed = false;
    for (a, b) in [
        (0.1, 0.2),
        (-0.0, -0.0),
        (1.0, -1.0),
        (f64::from_bits(1), 0.0),
    ] {
        let (expected, observations) = runner.compare_add_scalar_f64(a, b, reference, ROUTES)?;
        println!(
            "{a:?} + {b:?} = 0x{:016x} ({})",
            expected.result.bits,
            reference.display_name()
        );
        if expected.result.bits != (a + b).to_bits() {
            eprintln!("Rust and VM results differ");
            failed = true;
        }
        for (backend, f) in &saved {
            let result = invoke_function(f, &[HostValue::F64(a), HostValue::F64(b)])
                .map_err(|e| format!("{} from image: {e:?}", backend.display_name()))?;
            if !matches!(result.return_value(), Some(HostValue::F64(n)) if n.to_bits() == expected.result.bits)
                || !result.output().is_empty()
            {
                return Err(
                    format!("{} image mismatch on {a:?} + {b:?}", backend.display_name()).into(),
                );
            }
        }
        if observations.len() != ROUTES.len()
            || observations
                .iter()
                .zip(ROUTES)
                .any(|(row, route)| row.backend != *route)
        {
            return Err("missing or duplicate Cerune route".into());
        }
        for check in observations {
            if !matches!(
                check.status,
                ScalarF64BackendStatus::Completed {
                    matches_reference_bits: true,
                    ..
                }
            ) {
                eprintln!("{}: {:?}", check.backend.display_name(), check.status);
                failed = true;
            }
        }
    }
    if failed {
        return Err("addition checks failed before timing".into());
    }
    eprintln!(
        "Image check passed for {} executors on all four inputs",
        saved.len()
    );
    drop(saved);
    let config = RunnerConfig {
        reference_backend: reference,
        absolute_tolerance_f64: 0.0,
        ..RunnerConfig::default()
    };
    let rows = runner.measure_add_scalar_f64(0.1, 0.2, ROUTES, &config)?;
    println!("route\tcalls\tmin ns\tmean ns\tmax ns");
    if !rows
        .iter()
        .map(|row| row.backend)
        .eq(ROUTES.iter().copied())
    {
        return Err("incomplete or reordered Cerune timings".into());
    }
    for row in rows {
        let label = row.backend.display_name();
        match row.status {
            BackendRunStatus::Completed {
                timing: TimingMeasurement::Measured(t),
                comparison,
            } if comparison.matches_reference && t.iterations > 0 => {
                println!(
                    "{label}\t{}\t{}\t{:.2}\t{}",
                    t.iterations, t.minimum_nanoseconds, t.mean_nanoseconds, t.maximum_nanoseconds
                );
            }
            status => {
                eprintln!("{label}: {status:?}");
                failed = true;
            }
        }
    }
    if failed {
        return Err("incomplete comparison".into());
    }
    Ok(())
}
