import assert from "node:assert/strict";
import test from "node:test";
import { createReportRunner } from "../src/report.ts";

function panel() {
  return {
    error: { textContent: "" },
    summary: { hidden: false },
    rows: {
      textContent: "previous result",
      replaceChildren() {
        this.textContent = "";
      },
    },
  };
}

test("a failed retry clears only its own results and releases both buttons", async () => {
  const observe = { textContent: "OBSERVE" };
  const benchmark = { textContent: "RUN BENCHMARK" };
  const status = {};
  const run = createReportRunner(observe, benchmark, status);
  const timings = panel();
  const observation = panel();
  const pending = Promise.withResolvers();
  const first = run(benchmark, timings, () => pending.promise);
  assert.equal(status.textContent, "Running");
  assert.equal(timings.summary.hidden, true);
  assert.equal(timings.rows.textContent, "");
  let calls = 0;
  await run(observe, observation, async () => {
    calls++;
  });
  await run(benchmark, timings, async () => {
    calls++;
  });
  assert.equal(calls, 0);
  pending.reject({ code: "invalid", message: "workload limit" });
  await first;
  assert.equal(status.textContent, "Failed");
  assert.equal(timings.error.textContent, "workload limit");
  assert.equal(timings.summary.hidden, true);
  assert.equal(timings.rows.textContent, "");
  assert.equal(observation.rows.textContent, "previous result");
  assert.equal(observation.summary.hidden, false);
  assert.equal(benchmark.textContent, "RUN BENCHMARK");
  assert.equal(benchmark.disabled, false);
  assert.equal(observe.disabled, false);

  await run(benchmark, timings, async () => {
    timings.rows.textContent = "new measurement";
  });
  assert.equal(status.textContent, "Completed");
  assert.equal(timings.error.textContent, "");
  assert.equal(timings.rows.textContent, "new measurement");
  assert.equal(timings.summary.hidden, false);
});

test("a validation or rendering error never leaves old or partial rows", async () => {
  const observe = { textContent: "OBSERVE" };
  const status = {};
  const run = createReportRunner(observe, {}, status);
  const observation = panel();
  for (const partial of [false, true]) {
    await run(observe, observation, () => {
      if (partial) observation.rows.textContent = "incomplete";
      throw new Error("missing decimal");
    });
    assert.equal(status.textContent, "Failed");
    assert.equal(observation.error.textContent, "missing decimal");
    assert.equal(observation.rows.textContent, "");
    assert.equal(observation.summary.hidden, true);
    assert.equal(observe.disabled, false);
  }
});
