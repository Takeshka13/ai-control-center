import assert from "node:assert/strict";
import test from "node:test";
import { categories, formats, passportCopy, passportError, presets } from "../src/modules/passport/model.ts";
import { formatBytes } from "../src/lib/bytes.ts";
import { clearSchedulerDraft, pendingSchedulerDraft, prepareScheduler, smartCopy } from "../src/modules/passport/smart-model.ts";

test("the five setup steps, daily actions and separate confirmation are localized", () => {
  for (const locale of ["en", "ru"]) {
    const c = smartCopy[locale];
    assert.equal(c.steps.length,5);
    for (const key of ["create","update","session","handoff","schedule","advanced","shareDoc","draftHint"]) assert.ok(c[key]);
  }
});

test("the Scheduler handoff preserves project and intent without granting approval", () => {
  prepareScheduler({project:"fixture",goal:"Review the archive workflow",spec:{preset:"standard",ids:[7]}});
  assert.equal(pendingSchedulerDraft().project,"fixture");
  assert.equal(pendingSchedulerDraft().spec.ids[0],7);
  assert.equal(pendingSchedulerDraft().approval,undefined);
  clearSchedulerDraft();
  assert.equal(pendingSchedulerDraft(),undefined);
});

test("Passport localizes categories, targets, presets and security feedback", () => {
  for (const locale of ["en", "ru"]) {
    const copy = passportCopy[locale];
    for (const key of categories) assert.ok(copy.categories[key]);
    for (const key of formats) assert.ok(copy.formats[key]);
    for (const key of presets) assert.ok(copy.presets[key]);
    assert.equal(passportError(locale, "passport_changed"), copy.errors.passport_changed);
    assert.equal(formatBytes(12000, locale), locale === "ru" ? "12 КБ" : "12 KB");
  }
});
