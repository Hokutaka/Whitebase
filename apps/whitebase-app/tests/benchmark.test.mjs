import assert from "node:assert/strict";
import test from "node:test";
import { runWasmBenchmark } from "../src/benchmark.ts";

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
