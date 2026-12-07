import type { NoticeKind } from "../src/lib/notice-labels.ts";
import type { Metric } from "../src/state/telemetry";

export function readPairingCode(fragment: string) {
  const code = new URLSearchParams(fragment.replace(/^#/, "")).get("pair");
  return code && /^[A-Za-z0-9_-]{43}$/.test(code) ? code : null;
}

type Bytes = { usedBytes: Metric<number>; totalBytes: Metric<number> };
export type Tokens = {
  input: number | null;
  output: number | null;
  cachedInput: number | null;
  total: number | null;
};
export type Agent = {
  status: string;
  model: string | null;
  tokens: Tokens | null;
  children: Agent[];
};
type Window = {
  usedPercent: number | null;
  remainingPercent: number | null;
  resetsAt: number | null;
  windowMinutes: number | null;
};
export type Tool = {
  id: string;
  installation: string;
  processStatus: string;
  taskStatus: string;
  sessionCount: number | null;
  activeSessions: number | null;
  agents: Agent[] | null;
  observedSessionUsage: Tokens | null;
  observedUsageAt: number | null;
  quota: {
    primary: Window | null;
    secondary: Window | null;
    observedAt: number;
  } | null;
  serviceUsage: {
    inputTokens: number;
    outputTokens: number;
    observedAt: number;
  } | null;
};
export type Frame = {
  schemaVersion: 1;
  instance: string;
  revision: number;
  sentAt: number;
  intervalSeconds: number;
  system: {
    schemaVersion: 1;
    measuredAtUnixMs: Metric<number>;
    cpuUsagePercent: Metric<number>;
    memory: Bytes;
    gpus: Metric<
      {
        usagePercent: Metric<number>;
        vramUsedBytes: Metric<number>;
        vramTotalBytes: Metric<number>;
      }[]
    >;
  } | null;
  providers: { schemaVersion: 1; updatedAt: number; tools: Tool[] } | null;
  scheduler?: {
    status: "unavailable" | "manual" | "automatic" | "night" | "paused";
    queued: number;
    running: number;
    completed: number;
    failed: number;
  };
  passport?: { passports: number; activeEntries: number; reviewEntries: number; updatedAt: number | null };
  doctor?: { status: "healthy" | "warning" | "error" | "unknown" | "notChecked"; warnings: number; errors: number; checkedAt: number; attention: boolean };
  events: { id: number; at: number; tool: string; kind: string }[];
  notices?: { id: number; at: number; kind: NoticeKind }[];
};

export function parseFrame(value: unknown): Frame | null {
  if (!value || typeof value !== "object") return null;
  const frame = value as Frame;
  if (
    frame.schemaVersion !== 1 ||
    typeof frame.instance !== "string" ||
    !Number.isSafeInteger(frame.revision) ||
    frame.revision < 1 ||
    !Number.isFinite(frame.sentAt) ||
    !Number.isFinite(frame.intervalSeconds) ||
    frame.intervalSeconds < 1 ||
    frame.intervalSeconds > 30 ||
    !Array.isArray(frame.events)
  )
    return null;
  if (
    frame.system !== null &&
    (frame.system?.schemaVersion !== 1 || !frame.system.memory)
  )
    return null;
  if (
    frame.providers !== null &&
    (frame.providers?.schemaVersion !== 1 ||
      !Array.isArray(frame.providers.tools))
  )
    return null;
  if (frame.scheduler !== undefined && (
    !frame.scheduler ||
    !["unavailable", "manual", "automatic", "night", "paused"].includes(frame.scheduler.status) ||
    [frame.scheduler.queued, frame.scheduler.running, frame.scheduler.completed, frame.scheduler.failed]
      .some((value) => !Number.isSafeInteger(value) || value < 0)
  )) return null;
  if (frame.passport !== undefined && (
    !frame.passport ||
    [frame.passport.passports, frame.passport.activeEntries, frame.passport.reviewEntries]
      .some((value) => !Number.isSafeInteger(value) || value < 0) ||
    (frame.passport.updatedAt !== null && (!Number.isSafeInteger(frame.passport.updatedAt) || frame.passport.updatedAt < 0))
  )) return null;
  if (frame.doctor !== undefined && (
    !frame.doctor || Object.keys(frame.doctor).length !== 5 ||
    !["healthy", "warning", "error", "unknown", "notChecked"].includes(frame.doctor.status) ||
    [frame.doctor.warnings, frame.doctor.errors, frame.doctor.checkedAt].some((value) => !Number.isSafeInteger(value) || value < 0) ||
    frame.doctor.attention !== (frame.doctor.warnings > 0 || frame.doctor.errors > 0)
  )) return null;
  if (frame.notices !== undefined && (!Array.isArray(frame.notices) || frame.notices.length > 16 ||
    frame.notices.some((notice) => !notice || !Number.isSafeInteger(notice.id) || !Number.isFinite(notice.at) ||
      !["started", "completed", "failed", "timedOut", "confirmation", "quotaBlocked", "checkpoint", "checkpointFailed"].includes(notice.kind))
  )) return null;
  return frame;
}

export function newer(current: Frame | null, incoming: Frame) {
  return (
    !current ||
    incoming.instance !== current.instance ||
    incoming.revision > current.revision
  );
}

export function backoff(failures: number) {
  return Math.min(12_000, 1000 * 2 ** Math.min(failures, 4));
}

export function isStale(
  measuredAt: number | undefined,
  serverNow: number | undefined,
  interval: number,
) {
  return (
    measuredAt === undefined ||
    serverNow === undefined ||
    measuredAt > serverNow + 1000 ||
    serverNow - measuredAt > Math.max(6000, interval * 3000)
  );
}

export async function readEvents(
  body: ReadableStream<Uint8Array>,
  receive: (name: string, value: unknown) => void,
) {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let buffer = "";
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return;
      buffer += decoder.decode(value, { stream: true });
      let end = buffer.indexOf("\n\n");
      while (end !== -1) {
        if (end > 54_000) throw new Error("Event too large");
        const event = buffer.slice(0, end);
        buffer = buffer.slice(end + 2);
        const lines = event.split("\n");
        const name = lines
          .find((line) => line.startsWith("event:"))
          ?.slice(6)
          .trim();
        const data = lines
          .filter((line) => line.startsWith("data:"))
          .map((line) => line.slice(5))
          .join("\n");
        if (name && data) receive(name, JSON.parse(data) as unknown);
        end = buffer.indexOf("\n\n");
      }
      if (buffer.length > 54_000) throw new Error("Event too large");
    }
  } finally {
    await reader.cancel().catch(() => undefined);
    reader.releaseLock();
  }
}
