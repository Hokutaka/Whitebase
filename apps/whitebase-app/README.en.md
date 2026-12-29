# Whitebase App

[日本語](README.md) · English

Compare results and timings for array addition, summation and scalar floating-point addition. The app displays the selected route under `ROUTE` at startup. The desktop app uses Tauri IPC. The browser uses HTTP when it can reach Whitebase Server and WebAssembly otherwise.

## Try the browser app

On Windows, install Node.js 24 and Rust, then run these commands from the repository root. See also the [development guide](../../CONTRIBUTING.en.md) and [route overview](../../docs/Overview.en.md).

```powershell
scripts\ops.bat setup
scripts\ops.bat web-dev
```

1. With Whitebase Server stopped, open the URL printed by the development server. Check that `ROUTE` reads `WebAssembly`.
2. Select `Array add` and `f32`, then press `RUN BENCHMARK`. You can select another operation while the status reads `Running`. The summary shows the submitted warmup and measurement counts under `Warmup / Iterations`.
3. Choose `Sum f64`, set input length to 10,000,000, warmup to 0 and iterations to 101. The workload exceeds the limit and the status changes to `Failed`. The error replaces the previous ranking and results. Set input length to 65,536 and iterations to 4 and try again. Check that the summary reads `0 / 4`.

## Check timing and responsiveness

Each browser WebAssembly benchmark starts a [Web Worker](src/benchmark.worker.ts) that initializes WASM and runs the operation. The [client](src/benchmark.ts) terminates the worker after a result or an error. The table shows the operation time measured by Runner. The wait from pressing the button to seeing results includes worker startup and initialization.

With Node.js 24 or later, run `npm --prefix apps/whitebase-app test` from the repository root. The [tests](tests/benchmark.test.mjs) simulate worker messages to check submitted values, retries and cleanup. The [retry tests](tests/report.test.mjs) check that only the submitted panel updates and that the app ignores duplicate submissions while busy.
