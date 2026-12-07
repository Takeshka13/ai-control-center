import type { Approval } from "@/modules/passport/model";
import type { ContextVersion } from "@/modules/passport/versions";

export type Mode = "manual" | "automatic" | "night" | "paused" | "unavailable";
export type Summary = {
  status: Mode;
  queued: number;
  running: number;
  completed: number;
  failed: number;
};

export const statuses = [
  "draft", "queued", "scheduled", "waitingForQuota", "running", "paused",
  "completed", "failed", "cancelled", "interrupted", "requiresConfirmation",
] as const;
export type JobStatus = typeof statuses[number];

export type Input = {
  name: string;
  description: string;
  prompt: string;
  project: string;
  tool: "codex";
  priority: number;
  scheduledAt: number | null;
  queueOrder: number;
  dependency: number | null;
  automatic: boolean;
  checkpoint: boolean;
  retries: number;
  timeoutMinutes: number;
  access: "readOnly" | "workspaceWrite";
  consentWrite: boolean;
  passport?: Approval;
  detachPassport?: boolean;
};

export type Job = Omit<Input, "consentWrite" | "passport" | "detachPassport"> & { id: number; status: JobStatus; updatedAt: number; passportAttached: boolean; passportChanged: boolean; contextVersion: ContextVersion | null };
export type Comparison = {
  project: string; checkpoint: string;
  changes: { added: number; changed: number; removed: number; files: [string, string][]; truncated: boolean } | null;
};
export type Run = {
  id: number;
  job: number;
  status: JobStatus;
  startedAt: number;
  endedAt: number | null;
  checkpoint: string | null;
  session: string | null;
  result: string | null;
  error: string | null;
  turn: string | null;
  events: number;
  model: string | null;
  totalTokens: number | null;
  tokens: { inputTokens: number | null; cachedInputTokens: number | null; outputTokens: number | null; reasoningOutputTokens: number | null } | null;
  comparison: Comparison | null;
};
export type Settings = { enabled: boolean; paused: boolean; concurrency: number };
export type NightSettings = { enabled: boolean; from: number; until: number; maxJobs: number; maxMinutes: number; pauseSeconds: number };
export type NightReport = {
  night: number; planned: number; completed: number; errors: number; interrupted: number;
  remaining: number; durationMs: number; checkpointCount: number; models: string[];
  tokenTotal: number | null; stop: string | null;
  comparisons: Comparison[];
};
export type Window = {
  usedPercent: number | null;
  resetsAt: number | null;
  windowMinutes: number | null;
};
export type View = {
  sampledAt: number;
  jobs: Job[];
  runs: Run[];
  settings: Settings;
  quota: { observedAt: number; primary: Window | null; secondary: Window | null } | null;
  quotaState: "unknown" | "available" | "exhausted";
  executorAvailable: boolean;
  night: NightSettings;
  nightJobs: number[];
  nightReport: NightReport | null;
};

export function localDateTime(at: number) {
  const date = new Date(at);
  return new Date(at - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}
