export type BenchmarkOperation = "add-array" | "add-scalar-f64" | "sum-f64";

export type BenchmarkPrecision = "f32" | "f64";

export interface BenchmarkRequest {
  operation: BenchmarkOperation;
  precision: BenchmarkPrecision;
  inputLength: number;
  warmupIterations: number;
  measuredIterations: number;
}

export interface BenchmarkReport {
  operation: BenchmarkOperation;
  precision: BenchmarkPrecision;
  inputLength: number;
  referenceBackend: string;
  warmupIterations: number;
  measuredIterations: number;
  absoluteTolerance: number;
  results: BackendResult[];
}

export interface BackendResult {
  backend: string;
  status: "completed" | "unavailable" | "failed";
  timingStatus: "measured" | "too-fast-to-measure" | null | undefined;
  iterations: number | null | undefined;
  totalNanoseconds: number | null | undefined;
  minimumNanoseconds: number | null | undefined;
  maximumNanoseconds: number | null | undefined;
  meanNanoseconds: number | null | undefined;
  matchesReference: boolean | null | undefined;
  mismatchCount: number | null | undefined;
  maximumAbsoluteError: number | null | undefined;
  error: string | null | undefined;
}

export type BenchmarkReply =
  { ok: true; report: BenchmarkReport } | { ok: false; error: string };

export async function runWasmBenchmark(
  request: BenchmarkRequest,
): Promise<BenchmarkReport> {
  // A single request owns this worker and its WASM heap, including failed runs.
  const worker = new Worker(new URL("./benchmark.worker.ts", import.meta.url), {
    type: "module",
  });
  try {
    const reply = await new Promise<BenchmarkReply>((resolve, reject) => {
      worker.onmessage = (event) => resolve(event.data);
      worker.onerror = (event) => {
        const message = event.message || "Web Worker で計測に失敗しました。";
        reject(new Error(message));
      };
      worker.onmessageerror = () =>
        reject(new Error("計測結果を読み取れませんでした。"));
      worker.postMessage(request);
    });
    if (!reply.ok) {
      throw new Error(reply.error);
    }
    return reply.report;
  } finally {
    worker.terminate();
  }
}
