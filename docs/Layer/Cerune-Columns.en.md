# Compare CPU, SIMD and GPU on the same columns

[日本語](Cerune-Columns.md) · [Cerune function](../../crates/backend/integration/contrast.ceru) · [Measurement code](../../crates/compute/whitebase-runner/examples/cerune_columns.rs) · [Single-call addition](Cerune-Integration.en.md)

`contrast(pixel, average)` subtracts the local average from a pixel. Supply two columns of integers to get one difference per position. A positive value marks a brighter pixel and a negative value marks a darker one.

```text
Pixel      64   160    14   255     0
Average    64   128   128   128   255
Difference  0    32  -114   127  -255
```

## Run the example

Follow the [build guide](../../CONTRIBUTING.en.md) and run the commands on Windows or Linux x86-64. The first command also runs in CI on both systems.

```sh
cargo run --locked -p whitebase-runner --example cerune_columns -- --check
cargo run --locked -p whitebase-runner --release --example cerune_columns
cargo run --locked -p whitebase-runner --release --features cerune-gpu --example cerune_columns -- vulkan hardware
```

- `--check` compares 67 results with independent Rust arithmetic. When positions 3, 4, 64 and 66 overflow together, require four failures, the first at index 3, and the same reason, instruction, NodeId and source span as the original SSA. Repeat on the original SSA and on each transformation Cerune provides, one pass at a time.
- The second command measures one CPU thread, four CPU threads and one SIMD thread processing four pixels at a time with SSE2.
- The third adds GPU runs with per-call setup and with a prepared device and shader. Select an API (`vulkan`, `dx12`, `metal`) and device kind (`hardware`, `software`) available on your system. An unavailable request exits with an error.

## Check the saved function too

[Cargo.toml](../../Cargo.toml) pins [Cerune development revision 685fd214](https://github.com/Cerune-Lang/Cerune/tree/685fd2142fd2f789bbb4f3a11b899f9365792915), which supports saving `i32` subtraction. Both `--check` and the checks before timing compile `contrast.ceru` once and prepare the batch kernel and the [saved functions](../../crates/compute/whitebase-runner/examples/saved/mod.rs) from the same program.

1. Reload IR and VM images in memory. Run the IR through HIR, MIR, SSA and four SSA passes applied individually. The VM runs its saved instructions. All eight functions must take two `i32` arguments, return an `i32` and retain a call depth limit of one.
2. Call each function once per pixel for 67 valid pairs, 67 pairs with four overflows, then the original 67 pairs again. Positions 3 and 64 test `i32::MIN - 1`. Positions 4 and 66 test `i32::MAX - (-1)`. Each call is independent, so the check continues after a failed pixel.
3. Compare values with Rust's `checked_sub`. Compare the failure reason, node ID, file ID and source span with the CPU run of the original SSA. Standard output must be empty on success and on failure.

The example releases the saved functions after these 1,608 calls and starts timing the batch kernels.

## Read the measurements

Prepare a kernel from the original SSA. For each of 65,539 positions `i`, use `(71*i+11)%256` as the pixel and `(43*i+59)%256` as the average. Rotate the first route each round. The runner defaults give three warmups and ten measurements. Check every output after each call.

Each measurement writes one JSON line to stdout. Progress goes to stderr.

| Field | Time covered |
| --- | --- |
| `call_ns` | From input validation through retrieving output and report. Source compilation precedes the measurement and comparison with Rust follows it. |
| `stage_ns` | CPU or SIMD column evaluation. On GPU the host measures recording commands, submitting and waiting for completion. |
| `setup_ns` / `prepared_setup_ns` | Per-call device setup / initial preparation for reuse. Count the latter once for the batch. |
| `pack_ns` / `upload_ns` / `read_ns` | Packing the GPU input / uploading / reading back results |

## Measurements

We used [Cerune 0029f89c](https://github.com/Cerune-Lang/Cerune/commit/0029f89c05de0eb5959417d091d431cffaa27f9c), a Ryzen 9 5950X, an RTX 3070, Windows x64 and Rust 1.98.0 in release mode. Each column represents one launch with the indicated GPU API. Values are median `call_ns` converted to milliseconds.

| Windows x64 | DX12 | Vulkan |
| --- | ---: | ---: |
| CPU × 1 | 46.36 | 44.43 |
| CPU × 4 | 22.11 | 13.87 |
| SIMD | 3.21 | 3.24 |
| GPU | 114.25 | 111.84 |
| GPU (`prepared-gpu`) | 7.13 | 6.95 |

The initial cost of the prepared device was 376.79 ms on DX12 and 73.43 ms on Vulkan. Include this cost when evaluating a single call. On Linux x64 (WSL with Rust 1.97.1), one CPU thread took 30.03 ms, four threads took 9.07 ms and SIMD took 2.59 ms. For this subtraction SIMD finished first because moving pixels to and from the GPU took a significant part of the call.
