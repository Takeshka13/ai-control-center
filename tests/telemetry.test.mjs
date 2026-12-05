import assert from "node:assert/strict";
import test from "node:test";
import { isTelemetrySample, latestTelemetry } from "../src/state/telemetry.ts";

const missing = { status: "unavailable" };
const zero = { status: "available", value: 0 };
const initial = {
  schemaVersion: 1,
  revision: 1,
  measuredAtUnixMs: { status: "available", value: 123 },
  cpu: {
    model: missing,
    physicalCores: missing,
    logicalCores: missing,
    usagePercent: zero,
  },
  memory: { totalBytes: missing, usedBytes: missing, availableBytes: missing },
  gpus: missing,
  disks: missing,
  processes: missing,
  system: { osVersion: missing, hostname: missing, uptimeSeconds: zero },
};

test("telemetry accepts zero and unavailable readings and rejects incompatible samples", () => {
  assert.equal(isTelemetrySample(initial), true);
  assert.equal(isTelemetrySample({ ...initial, schemaVersion: 2 }), false);
  assert.equal(isTelemetrySample({ ...initial, revision: 0 }), false);
  assert.equal(
    isTelemetrySample({
      ...initial,
      cpu: { ...initial.cpu, usagePercent: { ...zero, value: 101 } },
    }),
    false,
  );
  assert.equal(
    isTelemetrySample({
      ...initial,
      processes: { status: "available", value: [{ pid: 7 }] },
    }),
    false,
  );
});

test("telemetry drops out-of-order and duplicate deliveries", () => {
  const next = { ...initial, revision: 2 };
  assert.equal(latestTelemetry(null, initial), initial);
  assert.equal(latestTelemetry(initial, next), next);
  assert.equal(latestTelemetry(next, initial), next);
  assert.equal(latestTelemetry(next, { ...next }), next);
});
