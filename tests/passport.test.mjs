import assert from "node:assert/strict";
import test from "node:test";
import { categories, formats, passportCopy, passportError, presets } from "../src/modules/passport/model.ts";
import { formatBytes } from "../src/lib/bytes.ts";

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
