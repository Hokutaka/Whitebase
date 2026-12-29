import assert from "node:assert/strict";
import test from "node:test";
import {
  formatSpeedup,
  runWasmBenchmark,
  summarizeTimings,
} from "../src/benchmark.ts";

const request = {
  operation: "add-array",
  precision: "f32",
  inputLength: 300000,
  warmupIterations: 0,
  measuredIterations: 12,
};

// Exercise the UI's message handling without running a browser or a compiler.
function installWorker(t) {
  const saved = globalThis.Worker;
  const workers = [];
  t.after(() => {
    if (saved === undefined) delete globalThis.Worker;
    else globalThis.Worker = saved;
  });
  globalThis.Worker = class {
    terminations = 0;
    constructor(url, options) {
      assert.equal(
        url.href,
        new URL("../src/benchmark.worker.ts", import.meta.url).href,
      );
      assert.equal(options.type, "module");
      workers.push(this);
    }
    postMessage(data) {
      this.request = structuredClone(data);
    }
    terminate() {
      this.terminations++;
    }
  };
  return workers;
}

test("keeps the submitted values and returns the complete worker report", async (t) => {
  const workers = installWorker(t);
  const input = { ...request };
  const pending = runWasmBenchmark(input);
  input.operation = "sum-f64";
  const [worker] = workers;
  assert.deepEqual(worker.request, request);
  assert.equal(worker.terminations, 0);
  const report = { ...request, results: [{ matchesReference: true }] };
  worker.onmessage({ data: { ok: true, report } });
  assert.deepEqual(await pending, report);
  assert.equal(worker.terminations, 1);
});

test("preserves a WASM error and starts the retry in a fresh worker", async (t) => {
  const workers = installWorker(t);
  const failed = runWasmBenchmark({ ...request, measuredIterations: 0 });
  workers[0].onmessage({ data: { ok: false, error: "invalid iterations" } });
  await assert.rejects(failed, { message: "invalid iterations" });
  assert.equal(workers[0].terminations, 1);

  const retry = runWasmBenchmark(request);
  const report = { ...request, results: [] };
  workers[1].onmessage({ data: { ok: true, report } });
  assert.deepEqual(await retry, report);
  assert.equal(workers[1].terminations, 1);
});

test("releases workers on script and message errors", async (t) => {
  const workers = installWorker(t);
  const startup = runWasmBenchmark(request);
  workers[0].onerror({ message: "script could not load" });
  await assert.rejects(startup, /script could not load/);
  const receive = runWasmBenchmark(request);
  workers[1].onmessageerror();
  await assert.rejects(receive, /計測結果/);
  const send = runWasmBenchmark({ ...request, operation: () => {} });
  await assert.rejects(send, { name: "DataCloneError" });
  assert.deepEqual(
    workers.map((worker) => worker.terminations),
    [1, 1, 1],
  );
});

function measured(backend, meanNanoseconds, matchesReference = true) {
  return {
    backend,
    status: "completed",
    timingStatus: "measured",
    matchesReference,
    meanNanoseconds,
  };
}

test("a faster mismatch keeps its timing but cannot win or get a speedup", () => {
  const rows = [
    measured("Rust Scalar", 100),
    measured("A", 10, false),
    measured("B", 50),
  ];
  const summary = summarizeTimings({
    referenceBackend: "Rust Scalar",
    results: rows,
  });
  assert.equal(summary.fastest, rows[2]);
  assert.deepEqual(summary.speedups, [1, null, 2]);
  assert.equal(rows[1].meanNanoseconds, 10);
});

test("only the declared reference can supply the baseline", () => {
  const first = measured("Rust Scalar", 4);
  const reference = measured("Cerune VM", 1.5);
  const report = { referenceBackend: "Cerune VM", results: [first, reference] };
  assert.deepEqual(summarizeTimings(report).speedups, [0.375, 1]);
  for (const rows of [
    [first],
    [first, { ...reference, matchesReference: false }],
    [first, { ...reference, timingStatus: "too-fast-to-measure" }],
  ]) {
    const summary = summarizeTimings({ ...report, results: rows });
    assert.equal(summary.fastest, first);
    assert.deepEqual(
      summary.speedups,
      rows.map(() => null),
    );
  }
});

test("no winner when no row has both a match and a valid measurement", () => {
  const row = measured("Rust Scalar", 1);
  const results = [
    { ...row, matchesReference: false },
    { ...row, matchesReference: null },
    { ...row, status: "failed" },
    { ...row, status: "unavailable" },
    { ...row, timingStatus: "too-fast-to-measure" },
    ...[null, undefined, 0, -1, NaN, Infinity].map((meanNanoseconds) => ({
      ...row,
      meanNanoseconds,
    })),
  ];
  assert.deepEqual(
    summarizeTimings({ referenceBackend: row.backend, results }),
    {
      fastest: null,
      speedups: results.map(() => null),
    },
  );
});

test("small positive ratios stay distinguishable from zero and missing data", () => {
  assert.equal(formatSpeedup(100 / 25_000), "<0.01x");
  assert.equal(formatSpeedup(0.005), "0.01x");
  assert.equal(formatSpeedup(2), "2.00x");
  assert.equal(formatSpeedup(null), "—");
});
