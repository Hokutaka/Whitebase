# Comparing 36 ways to call the same Cerune function

[日本語](Cerune-Integration.md) · [Input](../../crates/backend/integration/add_scalar_f64.ceru) · [Runnable example](../../crates/compute/whitebase-runner/examples/cerune_routes.rs)

Call `add(lhs: f64, rhs: f64)` on four executors, SSA with constant folding, copy elimination, conditional constant propagation or loop-invariant code motion, and twenty-eight generated variants.

```text
add_scalar_f64.ceru
  └─ Cerune HIR
       ├─ HIR / MIR / SSA / SSA + ssa-const-fold-v1 / SSA + ssa-copy-elim-v1 / SSA + ssa-sccp-v1 / SSA + ssa-licm-v1
       ├─ bytecode → VM
       ├─ C / LLVM / QBE → shared library
       ├─ MIR ─┬─ directly ──────────────────────┐
       │       ├─ SSA → MIR ─────────────────────┼─ LIR → default / register reuse → ASM / Native Object
       │       ├─ SSA → ssa-const-fold-v1 → MIR ─┤
       │       ├─ SSA → ssa-copy-elim-v1 → MIR ──┤
       │       ├─ SSA → ssa-sccp-v1 → MIR ───────┤
       │       └─ SSA → ssa-licm-v1 → MIR ───────┘
       └─ WAT library → wasmi
                 ↓
        ComputeBackend::add_scalar_f64(lhs, rhs)
                 ↓
        Runner → compare_add_scalar_f64 / measure_add_scalar_f64
```

## Run

Follow the [development setup](../../CONTRIBUTING.en.md). On Windows x64 use MSVC, Clang and LLD. On Linux x64 (GNU) install C and C++ compilers and Clang, then run `bash scripts/linux-native.sh release`. Keep LF endings for that script when sharing a Windows checkout with WSL.

Put QBE 1.3 on PATH or set `WHITEBASE_QBE` to its executable. Windows uses `amd64_win` and Linux uses `amd64_sysv`. To choose a Clang version that reads the emitted LLVM IR, set `WHITEBASE_LLVM_CLANG`.

```sh
cargo run --locked --release -p whitebase-runner --example cerune_routes
```

Each route must match all 64 bits of the VM result. The example also checks the VM against Rust addition.

Before timing, Whitebase saves the addition function as IR and VM images in memory and loads both. It tries HIR, MIR, SSA and four SSA passes from the IR image and the saved instructions from the VM image. Each of these eight checks verifies the `add(f64, f64) -> f64` signature, a depth limit of one, all 64 result bits and empty output on all four inputs. These executors already appear in the 36 measured routes. The timing table covers repeated calls after preparation.

| Input | Expected bits | Property |
| --- | --- | --- |
| `0.1 + 0.2` | `3fd3333333333334` | Rounded inputs sum to one ULP above the nearest representation of 0.3 |
| `-0.0 + -0.0` | `8000000000000000` | Signed zero |
| `1.0 + -1.0` | `0000000000000000` | Cancellation |
| `f64::from_bits(1) + 0.0` | `0000000000000001` | Smallest positive subnormal |

## Prepare the function

[Cargo.toml](../../Cargo.toml) pins all adapters to [Cerune development revision 685fd214](https://github.com/Cerune-Lang/Cerune/tree/685fd2142fd2f789bbb4f3a11b899f9365792915). The [backend bridge](../../crates/backend/integration/whitebase-backend-bridge/src/cerune.rs) reports capabilities and availability to Core.

| Route | Work before timing |
| --- | --- |
| HIR, MIR, SSA, VM | `whitebase-cerune-vm-adapter` keeps a function prepared by `resolve_ir_function` or `resolve_function`. The SSA variant selects the requested pass. |
| C, LLVM, QBE | Expose a host symbol, build a shared library and load the function. |
| ASM and Native Object on Linux x64 (GNU) | Export `add` with the [Cerune library API](https://github.com/Cerune-Lang/Cerune/blob/685fd2142fd2f789bbb4f3a11b899f9365792915/docs/design/native-library.en.md). Before linking, check the `Abi::Direct` convention, the symbol `cerune_export_add` and the signature `(f64, f64) -> f64`. |
| ASM and Native Object on Windows x64 | Add an entry point that jumps to `add` in ASM. In COFF, expose the function under the host symbol before linking. |
| WAT | Prefix the same function with `pub`, export just `add` via `emit_library` and check its signature in wasmi. |

WAT and both Linux adapters share the [public declaration](../../crates/backend/integration/scalar_library.rs). Offsets count the leading `pub `. Inspect the Linux instructions before linking with `NativeInput::Mir.linux_library()?.native_program()`. The library’s `export_manifest()` lists the function name, types and declaration span.

### Check which loads disappeared

[Instruction selection](../../crates/backend/integration/native_input.rs) takes six MIR inputs. One comes directly from HIR, one takes the SSA round trip and four each run a single SSA pass. Each input has a default variant and one with register reuse. For each of these 12 settings, build one shared library from assembly and another from the object. The example labels the second selection `register reuse`.

On both Windows and Linux this version of `add` saves two loads immediately following stores for every input. Unit tests check the count with `reused_loads()`, compare all origins and require changes in both assembly and object bytes. The timings below include calling the shared library and retrieving the result.

## Runner API

- `compare_add_scalar_f64` takes a reference and an ordered list of targets. It reports results and bit matches, unavailable routes, and execution failures. Repeated targets appear once in first-seen order.
- `measure_add_scalar_f64` times selected targets. `run_add_scalar_f64_benchmark` times every registered implementation of this operation. For decimal rounding studies, `observe_add_scalar_f64` takes decimal strings and uses their decimal sum as the reference.
- The example exits with status 1 on any missing route, mismatch, failure or unmeasurable result and prints the other results.

## What a pull request checks

[Windows and Linux CI](../../.github/workflows/main.yml) run the example above in debug mode. Each route must be present, all four results must match bit for bit, and every route must return timing data in the requested order. Use dedicated runs for the release performance comparison below.

[QBE setup](../../scripts/ci-cerune-qbe.cjs) reads the QBE 1.3 archive in the Cerune checkout that Cargo fetched. It verifies the SHA-256 digest before extraction, so the job can use the same sources even during an outage of the QBE distribution site.

The [loop example](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/ssa-licm.en.md) computes a row of pixels. The [register reuse example](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/native-encoder.en.md) shows each store and the omitted load.

## Mean time per host call

At the time of these measurements, Whitebase added a jump in Linux assembly and used `objcopy` to rename the ELF symbol. Both Linux routes now call `cerune_export_add` directly.

Median of three mean times per route, each from a fresh release process on a Ryzen 9 5950X using [Cerune 4137e87a](https://github.com/Cerune-Lang/Cerune/commit/4137e87aba321db6d0370c1874f0c050e21f1803). Windows x64 used Rust 1.98.0. Linux x64 ran under WSL Ubuntu with Rust 1.97.1 and Clang 18 for LLVM.

| Route | Windows ns | Linux ns |
| --- | ---: | ---: |
| HIR | 1010.94 | 665.89 |
| MIR | 514.34 | 363.18 |
| SSA | 587.06 | 460.97 |
| SSA + `ssa-const-fold-v1` | 648.74 | 449.92 |
| SSA + `ssa-copy-elim-v1` | 596.33 | 462.60 |
| SSA + `ssa-sccp-v1` | 591.66 | 431.50 |
| SSA + `ssa-licm-v1` | 599.95 | 428.77 |
| VM | 461.66 | 279.28 |
| C | 4.01 | 5.32 |
| LLVM | 6.05 | 4.92 |
| QBE | 7.34 | 6.19 |
| WAT | 107.56 | 104.18 |

Compare default instruction selection with register reuse for each input. All times are ns per call.

| Artifact and input | Windows | With reuse | Linux | With reuse |
| --- | ---: | ---: | ---: | ---: |
| ASM · MIR | 10.70 | 9.34 | 9.37 | 8.54 |
| ASM · SSA | 13.16 | 10.95 | 11.08 | 9.38 |
| ASM · SSA + `ssa-const-fold-v1` | 12.48 | 10.93 | 11.30 | 9.35 |
| ASM · SSA + `ssa-copy-elim-v1` | 12.24 | 12.30 | 11.00 | 9.37 |
| ASM · SSA + `ssa-sccp-v1` | 13.03 | 10.98 | 11.06 | 9.97 |
| ASM · SSA + `ssa-licm-v1` | 12.30 | 10.93 | 11.03 | 9.48 |
| Native Object · MIR | 10.65 | 9.32 | 9.39 | 8.53 |
| Native Object · SSA | 13.53 | 10.92 | 10.97 | 9.37 |
| Native Object · SSA + `ssa-const-fold-v1` | 12.61 | 12.09 | 12.41 | 9.39 |
| Native Object · SSA + `ssa-copy-elim-v1` | 12.29 | 10.99 | 10.92 | 9.43 |
| Native Object · SSA + `ssa-sccp-v1` | 14.35 | 10.92 | 10.91 | 9.42 |
| Native Object · SSA + `ssa-licm-v1` | 12.30 | 10.94 | 10.96 | 9.76 |

Warm up for three batches of 10,000 calls and time ten more. As soon as the clock stops for a batch, compare its last value with the reference. Update the total, shortest and longest times, mismatch count and maximum absolute error in place. These counters use constant space as the number of batches grows. Per-call minima round down, maxima round up and the mean divides total time by 100,000 calls. Any zero-duration batch yields `TooFastToMeasure`.

`prepare_add_scalar_f64` looks up each backend and checks support and availability before warmup. Times include invoking the selected backend, passing arguments and retrieving results. WAT also locks its store. This function adds two `f64` parameters. It has no constant expression, branch, loop or integer copy to remove, so treat the timing variation among the SSA variants as noise. To measure copy elimination, use [the integer swap example](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/ssa-copy-elimination.en.md). For conditional constant propagation, use [the packet counting example](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/ssa-sccp.en.md). For a loop timed inside Cerune, see [the std:time example](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/experiments/timing/README.en.md).

The previous loop searched the list on every addition, so late registrations paid more for lookup. On Windows the same ASM + SSA code took 66.00 ns with lookup and 12.45 ns per prepared call. Account for the change in timing scope when comparing older records.
