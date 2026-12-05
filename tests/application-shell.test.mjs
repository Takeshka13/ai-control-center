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

test("both themes define the same semantic colors with readable text and focus contrast", async () => {
  const css = await readFile(
    new URL("../src/index.css", import.meta.url),
    "utf8",
  );
  const palettes = [
    ...css.matchAll(/:root(?:\[data-theme="light"\])?\s*\{([^}]+)\}/g),
  ].map(([, rules]) =>
    Object.fromEntries(
      [...rules.matchAll(/--ds-([\w-]+):\s*#([\da-f]{6})/gi)].map(
        ([, key, value]) => [key, luminance(value)],
      ),
    ),
  );
  assert.equal(palettes.length, 2);
  assert.deepEqual(
    Object.keys(palettes[0]).sort(),
    Object.keys(palettes[1]).sort(),
  );
  for (const colors of palettes) {
    for (const surface of ["background", "surface", "shell"]) {
      for (const marker of [
        "text",
        "muted",
        "accent",
        "success",
        "warning",
        "danger",
      ]) {
        const [lighter, darker] = [colors[surface], colors[marker]].sort(
          (a, b) => b - a,
        );
        assert.ok(
          (lighter + 0.05) / (darker + 0.05) >= 4.5,
          `${marker} on ${surface}`,
        );
      }
    }
  }
});
