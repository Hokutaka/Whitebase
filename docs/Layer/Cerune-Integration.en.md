# Comparing fifteen ways to call the same Cerune function

[日本語](Cerune-Integration.md) · [Input](../../crates/backend/integration/add_scalar_f64.ceru) · [Runnable example](../../crates/compute/whitebase-runner/examples/cerune_routes.rs)

Call `add(lhs: f64, rhs: f64)` on four executors, SSA with explicit constant folding, and ten generated variants.

```text
add_scalar_f64.ceru
  └─ Cerune HIR
       ├─ HIR / MIR / SSA / SSA + ssa-const-fold-v1
       ├─ bytecode → VM
       ├─ C / LLVM / QBE → shared library
       ├─ MIR ─┬─ directly ──────────────────────┐
       │       ├─ SSA → MIR ─────────────────────┼─ ASM / Native Object → shared library
       │       └─ SSA → ssa-const-fold-v1 → MIR ─┘
       └─ WAT library → wasmi
                 ↓
        ComputeBackend::add_scalar_f64(lhs, rhs)
                 ↓
        Runner → compare_add_scalar_f64 / measure_add_scalar_f64
```

## Run

Follow the [development setup](../../CONTRIBUTING.en.md). On Windows x64 use MSVC, Clang and LLD. On Linux x64 install C and C++ compilers, Clang and objcopy, then run `bash scripts/linux-native.sh release`. Keep LF endings for that script when sharing a Windows checkout with WSL.

Put QBE 1.3 on PATH or set `WHITEBASE_QBE` to its executable. Windows uses `amd64_win` and Linux uses `amd64_sysv`. To choose a Clang version that reads the emitted LLVM IR, set `WHITEBASE_LLVM_CLANG`.

```sh
cargo run --locked --release -p whitebase-runner --example cerune_routes
```

Each route must match all 64 bits of the VM result. The example also checks the VM against Rust addition.

| Input | Expected bits | Property |
| --- | --- | --- |
| `0.1 + 0.2` | `3fd3333333333334` | Rounded inputs sum to one ULP above the nearest representation of 0.3 |
| `-0.0 + -0.0` | `8000000000000000` | Signed zero |
| `1.0 + -1.0` | `0000000000000000` | Cancellation |
| `f64::from_bits(1) + 0.0` | `0000000000000001` | Smallest positive subnormal |

## Prepare the function

All adapters use the same Cerune revision from [Cargo.toml](../../Cargo.toml). The [backend bridge](../../crates/backend/integration/whitebase-backend-bridge/src/cerune.rs) reports capabilities and availability to Core.

| Route | Work before timing |
| --- | --- |
| HIR, MIR, SSA, VM | `whitebase-cerune-vm-adapter` keeps a function prepared by `resolve_ir_function` or `resolve_function`. Only the selected variant runs the folding pass. |
| C, LLVM, QBE, ASM | Expose a host symbol, build a shared library and load the function. |
| Native Object | Adapt the function symbol in Windows COFF or Linux ELF and link it. |
| WAT | Prefix the same function with `pub`, export just `add` via `emit_library` and check its signature in wasmi. |

## Runner API

- `compare_add_scalar_f64` takes a reference and an ordered list of targets. It reports results and bit matches, unavailable routes, and execution failures. Repeated targets appear once in first-seen order.
- `measure_add_scalar_f64` times selected targets. `run_add_scalar_f64_benchmark` times every registered implementation of this operation. For decimal rounding studies, `observe_add_scalar_f64` takes decimal strings and uses their decimal sum as the reference.
- The example exits with status 1 on any missing route, mismatch, failure or unmeasurable result and prints the other results.

## Mean time per host call

One Release run per system on a Ryzen 9 5950X using [Cerune 868ee4ec](https://github.com/Cerune-Lang/Cerune/commit/868ee4ec41db1327cff63a7174f711fc68ad5cdd). Windows x64 used Rust 1.98.0. Linux x64 ran under WSL Ubuntu with Rust 1.97.1 and Clang 18 for LLVM.

| Route | Windows ns | Linux ns |
| --- | ---: | ---: |
| HIR | 845.77 | 634.03 |
| MIR | 512.15 | 352.19 |
| SSA | 579.63 | 410.83 |
| SSA + `ssa-const-fold-v1` | 579.31 | 409.76 |
| VM | 455.09 | 288.14 |
| C | 3.92 | 4.01 |
| LLVM | 5.16 | 5.18 |
| QBE | 7.26 | 6.41 |
| WAT | 105.37 | 92.00 |
| ASM | 10.85 | 9.62 |
| ASM + SSA | 12.45 | 10.83 |
| ASM + SSA + `ssa-const-fold-v1` | 12.47 | 10.95 |
| Native Object | 11.44 | 9.40 |
| Native Object + SSA | 12.32 | 10.81 |
| Native Object + SSA + `ssa-const-fold-v1` | 12.23 | 10.87 |

Warm up for three batches of 10,000 calls and time ten more. Check the final result of every measured batch after timing. Per-call minima round down, maxima round up and the mean divides total time by 100,000 calls. Any zero-duration batch yields `TooFastToMeasure`.

`prepare_add_scalar_f64` looks up each backend and checks support and availability before warmup. Times include invoking the selected backend, passing arguments and retrieving results. WAT also locks its store. Both operands are parameters, so this workload cannot demonstrate a speedup from folding constants. For a loop timed inside Cerune, see [the std:time example](https://github.com/Cerune-Lang/Cerune/blob/868ee4ec41db1327cff63a7174f711fc68ad5cdd/experiments/timing/README.en.md).

The previous loop searched the list on every addition, so late registrations paid more for lookup. On Windows the same ASM + SSA code took 66.00 ns with lookup and 12.45 ns per prepared call. Account for the change in timing scope when comparing older records.
