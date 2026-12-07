import assert from "node:assert/strict";
import test from "node:test";
import {
  backoff,
  isStale,
  newer,
  parseFrame,
  readPairingCode,
  readEvents,
} from "../mobile/connection.ts";

test("only pairing fragments with a valid invitation trigger a new pairing", () => {
  const code = "A".repeat(43);
  assert.equal(readPairingCode(`#pair=${code}`), code);
  assert.equal(readPairingCode("#pair=expired"), null);
  assert.equal(readPairingCode("#overview"), null);
  assert.equal(readPairingCode(""), null);
});

const frame = {
  schemaVersion: 1,
  instance: "a",
  revision: 1,
  sentAt: 8500,
  intervalSeconds: 2,
  system: null,
  providers: null,
  events: [],
};

test("the Passport projection retains only well-formed aggregate counts", () => {
  const passport = { passports: 1, activeEntries: 3, reviewEntries: 2, updatedAt: 8500 };
  assert.equal(parseFrame({ ...frame, passport })?.passport, passport);
  assert.equal(parseFrame({ ...frame, passport: { ...passport, activeEntries: -1 } }), null);
  assert.equal(parseFrame({ ...frame, passport: { ...passport, updatedAt: "8500" } }), null);
});

test("the Doctor mobile projection excludes findings and rejects inconsistent attention", () => {
  const doctor = { status: "warning", warnings: 1, errors: 0, checkedAt: 8500, attention: true };
  assert.equal(parseFrame({ ...frame, doctor })?.doctor, doctor);
  assert.equal(parseFrame({ ...frame, doctor: { ...doctor, log: "private" } }), null);
  assert.equal(parseFrame({ ...frame, doctor: { ...doctor, attention: false } }), null);
});

test("mobile feed rejects incompatible frames and duplicate revisions", () => {
  assert.equal(parseFrame({ ...frame, schemaVersion: 9 }), null);
  assert.equal(parseFrame({ ...frame, revision: 0 }), null);
  assert.equal(
    parseFrame({ ...frame, providers: { schemaVersion: 2, tools: [] } }),
    null,
  );
  assert.equal(parseFrame(frame), frame);
  assert.equal(newer(frame, frame), false);
  assert.equal(newer(frame, { ...frame, instance: "b" }), true);
});

test("mobile freshness uses the measurement and reconnect delays are bounded", () => {
  assert.equal(isStale(2000, 9000, 2), true);
  assert.equal(isStale(2000, 9000, 10), false);
  assert.equal(isStale(undefined, 9000, 2), true);
  assert.equal(isStale(99000, 9000, 2), true);
  assert.deepEqual(
    Array.from({ length: 7 }, (_, index) => backoff(index)),
    [1000, 2000, 4000, 8000, 12000, 12000, 12000],
  );
});

test("the optional scheduler projection accepts only known modes and nonnegative counts", () => {
  const scheduler = { status: "paused", queued: 2, running: 0, completed: 1, failed: 0 };
  assert.equal(parseFrame({ ...frame, scheduler })?.scheduler, scheduler);
  assert.equal(parseFrame({ ...frame, scheduler: { ...scheduler, queued: -1 } }), null);
  assert.equal(parseFrame({ ...frame, scheduler: { ...scheduler, status: "editing" } }), null);
  assert.equal(parseFrame(frame)?.scheduler, undefined);
});

test("the mobile notification feed accepts bounded generic events", () => {
  const notices = [{ id: 1, at: 2400, kind: "completed" }];
  assert.equal(parseFrame({ ...frame, notices })?.notices, notices);
  assert.equal(parseFrame({ ...frame, notices: [{ id: 1, at: 2400, kind: "phoneConnected" }] }), null);
  assert.equal(parseFrame({ ...frame, notices: Array(17).fill(notices[0]) }), null);
});

test("SSE parser receives split samples and heartbeat and rejects oversized messages", async () => {
  const encoder = new TextEncoder();
  function source(...pieces) {
    return new ReadableStream({
      start(controller) {
        for (const piece of pieces) controller.enqueue(encoder.encode(piece));
        controller.close();
      },
    });
  }
  const decoded = [];
  await readEvents(
    source(
      "event: sample\ndat",
      'a: {"revision":2}\n\nevent: heart',
      'beat\ndata: {"sentAt":3}\n\n',
    ),
    (...event) => decoded.push(event),
  );
  assert.deepEqual(decoded, [
    ["sample", { revision: 2 }],
    ["heartbeat", { sentAt: 3 }],
  ]);
  await assert.rejects(
    readEvents(source("x".repeat(55_000)), () => {}),
    /too large/,
  );
});
