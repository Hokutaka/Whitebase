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

type MeasuredResult = BackendResult & { meanNanoseconds: number };

function comparable(row: BackendResult): row is MeasuredResult {
  return (
    row.status === "completed" &&
    row.timingStatus === "measured" &&
    row.matchesReference === true &&
    typeof row.meanNanoseconds === "number" &&
    Number.isFinite(row.meanNanoseconds) &&
    row.meanNanoseconds > 0
  );
}

export function summarizeTimings(report: BenchmarkReport) {
  const rows = report.results.filter(comparable);
  const reference = rows.find((row) => row.backend === report.referenceBackend);
  const fastest = rows.reduce<MeasuredResult | null>(
    (best, row) =>
      !best || row.meanNanoseconds < best.meanNanoseconds ? row : best,
    null,
  );
  const speedups = report.results.map((row) => {
    if (!reference || !comparable(row)) return null;
    const ratio = reference.meanNanoseconds / row.meanNanoseconds;
    return Number.isFinite(ratio) && ratio > 0 ? ratio : null;
  });
  return { fastest, speedups };
}

export function formatSpeedup(speedup: number | null): string {
  if (speedup === null) return "—";
  return speedup < 0.005 ? "<0.01x" : `${speedup.toFixed(2)}x`;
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
