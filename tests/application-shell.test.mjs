import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import {
  sectionFromHash,
  sectionHref,
  sections,
} from "../src/shell/navigation.ts";
import { shellMessages } from "../src/shell/messages.ts";
import { subscribeToFeed } from "../src/state/subscribe-to-feed.ts";
import {
  isTheme,
  palettes,
  resolveTheme,
  themeIds,
} from "../src/themes/registry.ts";

test("all twelve routes have stable, unique links and names in both languages", () => {
  assert.equal(new Set(sections).size, 12);
  for (const section of sections) {
    assert.equal(sectionFromHash(sectionHref(section)), section);
    for (const locale of ["en", "ru"])
      assert.ok(shellMessages[locale].sections[section]);
  }
  for (const unsupported of [
    "",
    "#/unsupported",
    "#/settings/other",
    "#__proto__",
  ]) {
    assert.equal(sectionFromHash(unsupported), "dashboard");
  }
});

test("cleanup cancels a late listener before an initial snapshot is read", async () => {
  let resolve;
  const subscribed = new Promise((done) => {
    resolve = done;
  });
  let closed = 0;
  const cleanup = subscribeToFeed({
    subscribe: () => subscribed,
    read: () => assert.fail("Snapshot read after cleanup"),
    receive: () => assert.fail("Value received after cleanup"),
    onError: () => assert.fail("Unexpected subscription error"),
  });
  cleanup();
  resolve(() => {
    closed += 1;
  });
  await subscribed;
  assert.equal(closed, 1);
});

test("cleanup ignores pending initial responses and old listener callbacks", async () => {
  let callback;
  let resolve;
  const snapshot = new Promise((done) => {
    resolve = done;
  });
  const received = [];
  let stopped = 0;
  const cleanup = subscribeToFeed({
    subscribe: async (receive) => {
      callback = receive;
      return () => {
        stopped += 1;
      };
    },
    read: () => snapshot,
    receive: (value) => received.push(value),
    onError: () => assert.fail("Unexpected subscription error"),
  });
  await new Promise(setImmediate);
  callback("event");
  cleanup();
  cleanup();
  callback("late event");
  resolve("late snapshot");
  await snapshot;
  assert.deepEqual(received, ["event"]);
  assert.equal(stopped, 1);
});

function luminance(hex) {
  const [red, green, blue] = hex.match(/\w{2}/g).map((part) => {
    const channel = Number.parseInt(part, 16) / 255;
    return channel <= 0.04045
      ? channel / 12.92
      : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return red * 0.2126 + green * 0.7152 + blue * 0.0722;
}

test("all palettes define readable text, status colors, controls and focus", async () => {
  const css = await readFile(
    new URL("../src/themes/palettes.css", import.meta.url),
    "utf8",
  );
  const palettes = [
    ...css.matchAll(/\[data-theme="([^"]+)"\]\s*\{([^}]+)\}/g),
  ].map(([, id, rules]) => [
    id,
    Object.fromEntries(
      [...rules.matchAll(/--ds-([\w-]+):\s*#([\da-f]{6})/gi)].map(
        ([, key, value]) => [key, value],
      ),
    ),
  ]);
  const expected = {
    dark: "9275f5 101116 191b23",
    light: "6343c4 f5f5fa ffffff",
    "electric-night": "c200fb 101012 1c1c1f",
    burgundy: "93032e 151515 241b20",
    cyberpunk: "fcee09 101014 202027",
    "deep-ocean": "00b4d8 030d1c 102137",
    emerald: "00d084 071a12 10291f",
    inferno: "ff4500 180d0d 2a1919",
    "midnight-blue": "4361ee 080c20 161d36",
    sakura: "ff85a1 20151e 33232f",
    arctic: "82cfff 111820 202c38",
    matcha: "718355 f1f4e8 e2e8d8",
    porcelain: "7856c8 f7f5f2 eae6e2",
  };
  assert.deepEqual(
    palettes.map(([id]) => id).sort(),
    Object.keys(expected).sort(),
  );
  function ratio(first, second) {
    const [lighter, darker] = [luminance(first), luminance(second)].sort(
      (a, b) => b - a,
    );
    return (lighter + 0.05) / (darker + 0.05);
  }
  function mix(first, second, weight) {
    return first
      .match(/../g)
      .map((value, index) =>
        Math.round(
          parseInt(value, 16) * weight +
            parseInt(second.slice(index * 2, index * 2 + 2), 16) * (1 - weight),
        )
          .toString(16)
          .padStart(2, "0"),
      )
      .join("");
  }
  for (const [id, colors] of palettes) {
    assert.equal(
      [colors.accent, colors.background, colors.surface].join(" "),
      expected[id],
    );
    assert.ok(
      ratio(colors.accent, colors["on-accent"]) >= 4.5,
      `${id} primary button`,
    );
    const selected = mix(colors["accent-ink"], colors.surface, 0.16);
    for (const surface of [
      colors.background,
      colors.surface,
      colors.shell,
      selected,
    ]) {
      for (const marker of ["text", "muted"]) {
        assert.ok(
          ratio(surface, colors[marker]) >= 4.5,
          `${id} ${marker} on ${surface}`,
        );
      }
      assert.ok(ratio(surface, colors["accent-ink"]) >= 3, `${id} focus`);
    }
    for (const status of ["success", "warning", "danger"]) {
      assert.ok(
        ratio(colors[status], mix(colors[status], colors.surface, 0.08)) >= 4.5,
        `${id} ${status} status`,
      );
    }
    const control = mix(colors.muted, colors.background, 0.72);
    assert.ok(ratio(colors.background, control) >= 3, `${id} control border`);
  }
});

test("the theme list agrees with SQLite and handles system and invalid values", async () => {
  const rust = await readFile(
    new URL("../src-tauri/src/settings.rs", import.meta.url),
    "utf8",
  );
  assert.deepEqual(
    [...themeIds].sort(),
    [...rust.matchAll(/\(Self::\w+, "([^"]+)"\)/g)].map(([, id]) => id).sort(),
  );
  assert.equal(new Set(themeIds).size, Object.keys(palettes).length + 1);
  assert.ok(themeIds.every(isTheme));
  assert.equal(isTheme("__proto__"), false);
  assert.equal(resolveTheme("system", true), "light");
  assert.equal(resolveTheme("system", false), "dark");
  assert.equal(resolveTheme("burgundy", true), "burgundy");
});
