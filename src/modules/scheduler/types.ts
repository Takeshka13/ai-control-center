export type Mode = "manual" | "automatic" | "paused" | "unavailable";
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
};

export type Job = Input & { id: number; status: JobStatus; updatedAt: number };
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
};
export type Settings = { enabled: boolean; paused: boolean; concurrency: number };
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
};

export function localDateTime(at: number) {
  const date = new Date(at);
  return new Date(at - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}
