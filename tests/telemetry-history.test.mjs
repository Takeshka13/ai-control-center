import assert from "node:assert/strict";
import test from "node:test";
import {
  appendHistory,
  chartSegments,
} from "../src/state/telemetry-history.ts";

const available = (value) => ({ status: "available", value });
const missing = { status: "unavailable" };
const sample = (
  revision,
  time,
  cpu = available(42),
  memory = available(25),
) => ({
  revision,
  measuredAtUnixMs: available(time),
  cpu: { usagePercent: cpu },
  memory: { usedBytes: memory, totalBytes: available(100) },
});

test("history retains at most one minute without filling absent samples", () => {
  let history = [];
  for (let second = 0; second < 100; second += 1) {
    history = appendHistory(history, sample(second + 1, second * 1000), 1);
  }
  assert.equal(history.length, 61);
  assert.equal(history[0].timestamp, 39_000);
  assert.equal(history.at(-1).cpu, 42);
  assert.equal(history.at(-1).ram, 25);
  assert.equal(appendHistory(history, sample(99, 120_000), 1), history);
  assert.equal(
    appendHistory(
      history,
      { ...sample(101, 120_000), measuredAtUnixMs: missing },
      1,
    ),
    history,
  );
  assert.equal(appendHistory(history, sample(101, 500), 1).length, 1);
});

test("chart places readings by timestamp and breaks lines on gaps or unavailable values", () => {
  let history = appendHistory([], sample(1, 0), 5);
  history = appendHistory(history, sample(2, 5000, available(0)), 1);
  history = appendHistory(history, sample(3, 6000, missing), 1);
  history = appendHistory(history, sample(4, 7000), 1);
  history = appendHistory(history, sample(5, 20000), 1);
  history = appendHistory(history, sample(7, 21000), 1);

  const segments = chartSegments(history, "cpu");
  assert.deepEqual(
    segments.map((segment) => segment.length),
    [2, 1, 1, 1],
  );
  assert.deepEqual(segments[0][1], { x: 44 / 60, percent: 0 });
  assert.equal(segments.at(-1)[0].x, 1);
  assert.deepEqual(
    chartSegments(history, "ram").map((segment) => segment.length),
    [4, 1, 1],
  );
});
