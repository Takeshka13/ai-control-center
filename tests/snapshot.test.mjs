import assert from "node:assert/strict";
import test from "node:test";
import { isSnapshot, latestSnapshot } from "../src/state/snapshot.ts";

const initial = {
  schemaVersion: 1,
  revision: 0,
  locale: "en",
  theme: "dark",
  intervalSeconds: 2,
  settingsWritable: true,
};
const latest = { ...initial, revision: 2, locale: "ru" };

test("validates the application snapshot and rejects unknown versions and malformed values", () => {
  assert.equal(isSnapshot(initial), true);
  assert.equal(isSnapshot(latest), true);
  for (const invalid of [
    null,
    {},
    { ...initial, schemaVersion: 2 },
    { ...initial, locale: "de" },
    { ...initial, theme: "purple" },
    { ...initial, intervalSeconds: 0 },
    { ...initial, settingsWritable: null },
    { ...initial, revision: -1 },
    { ...initial, revision: 1.5 },
    { ...initial, revision: 0x100000000 },
  ]) {
    assert.equal(isSnapshot(invalid), false);
  }
});

test("accepts the first and newest snapshot while ignoring stale and duplicate revisions", () => {
  assert.equal(latestSnapshot(null, initial), initial);
  assert.equal(latestSnapshot(initial, latest), latest);
  assert.equal(latestSnapshot(latest, initial), latest);
  assert.equal(latestSnapshot(latest, { ...latest }), latest);
});
