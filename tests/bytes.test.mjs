import assert from "node:assert/strict";
import test from "node:test";
import { formatBytes } from "../src/lib/bytes.ts";

test("byte formatting uses decimal units and localized labels", () => {
  assert.equal(formatBytes(0, "en"), "0 B");
  assert.equal(formatBytes(999, "en"), "999 B");
  assert.equal(formatBytes(1024, "en"), "1.02 KB");
  assert.equal(formatBytes(1_500_000, "ru"), "1,5 МБ");
  assert.equal(formatBytes(10 ** 9, "en"), "1 GB");
  assert.equal(formatBytes(10 ** 12, "ru"), "1 ТБ");
  assert.equal(formatBytes(-5, "en"), "—");
});
