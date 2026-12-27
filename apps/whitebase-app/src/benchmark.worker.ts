import initWasm, { run_benchmark } from "./wasm/whitebase_wasm";
import type { BenchmarkReply, BenchmarkRequest } from "./benchmark";

self.onmessage = async ({ data }: MessageEvent<BenchmarkRequest>) => {
  let reply: BenchmarkReply;
  try {
    await initWasm();
    const report = run_benchmark(
      data.operation,
      data.precision,
      data.inputLength,
      data.warmupIterations,
      data.measuredIterations,
    );
    reply = { ok: true, report };
  } catch (error) {
    reply = {
      ok: false,
      error: error instanceof Error ? error.message : String(error),
    };
  }
  self.postMessage(reply);
};
