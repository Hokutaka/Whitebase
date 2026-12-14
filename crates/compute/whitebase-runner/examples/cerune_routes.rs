//! Check each Cerune addition before reporting its prepared host-call timing.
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

fn main() -> Result<(), Box<dyn Error>> {
    let runner = Runner::new();
    let reference = CeruneVm;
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
