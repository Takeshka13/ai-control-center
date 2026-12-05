export type ProviderStatus =
  | "unavailable"
  | "unknown"
  | "installed"
  | "running"
  | "idle"
  | "active"
  | "error"
  | "stale";

type Timing = {
  startedAt: number | null;
  endedAt: number | null;
  durationMs: number | null;
};

export type Tokens = {
  input: number | null;
  cachedInput: number | null;
  output: number | null;
  total: number | null;
};

export type QuotaWindow = {
  usedPercent: number | null;
  remainingPercent: number | null;
  windowMinutes: number | null;
  resetsAt: number | null;
};

export type Session = {
  id: string;
  parentId: string | null;
  role: string | null;
  model: string | null;
  project: string | null;
  engineVersion: string | null;
  current: boolean;
  updatedAt: number;
  totalTokens: Tokens | null;
  limits: {
    limitId: string | null;
    observedAt: number;
    primary: QuotaWindow | null;
    secondary: QuotaWindow | null;
  } | null;
  task: Timing & {
    status: ProviderStatus;
    error: string | null;
    tokens: Tokens | null;
  };
};

export type McpCall = {
  model: string | null;
  status: ProviderStatus;
  startedAt: number | null;
  finishedAt: number;
  durationMs: number | null;
  httpStatus: number | null;
  tokens: Tokens | null;
};

export type Tool = {
  id: string;
  name: string;
  version: string | null;
  installation: ProviderStatus;
  processStatus: ProviderStatus;
  taskStatus: ProviderStatus;
  resources: {
    count: number;
    cpuPercent: number | null;
    memoryBytes: number | null;
    cpuSamples: number;
    memorySamples: number;
  } | null;
  sessions: Session[] | null;
  calls: McpCall[] | null;
  serviceUsage: {
    range: string | null;
    observedAt: number;
    requests: number;
    successRate: number;
    inputTokens: number;
    outputTokens: number;
  } | null;
  updatedAt: number;
  sources: string[];
  confidence: "observed" | "unknown";
  capabilities: Record<string, boolean>;
};

export type ProviderSnapshot = {
  schemaVersion: 1;
  revision: number;
  updatedAt: number;
  tools: Tool[];
};
type Filter = "detected" | "all" | "running" | "active";
type Sort = "name" | "cpu" | "memory" | "activity";

export function isProviderSnapshot(value: unknown): value is ProviderSnapshot {
  if (!value || typeof value !== "object") return false;
  const { schemaVersion, revision, updatedAt, tools } = value as Record<
    string,
    unknown
  >;
  return (
    schemaVersion === 1 &&
    typeof revision === "number" &&
    Number.isSafeInteger(revision) &&
    revision > 0 &&
    typeof updatedAt === "number" &&
    Number.isSafeInteger(updatedAt) &&
    Array.isArray(tools) &&
    tools.every(
      (tool) =>
        tool &&
        typeof tool === "object" &&
        typeof tool.id === "string" &&
        typeof tool.name === "string" &&
        Array.isArray(tool.sources),
    )
  );
}

export function filterProviders(
  tools: readonly Tool[],
  filter: Filter,
  sort: Sort,
) {
  return tools
    .filter((tool) => {
      if (filter === "detected")
        return (
          tool.installation === "installed" ||
          Boolean(tool.sessions?.length || tool.calls?.length)
        );
      if (filter === "running") return tool.processStatus === "running";
      if (filter === "active") return tool.taskStatus === "active";
      return true;
    })
    .sort((a, b) => {
      const resource = sort === "cpu" ? "cpuPercent" : "memoryBytes";
      const compare =
        sort === "cpu" || sort === "memory"
          ? (b.resources?.[resource] ?? -1) - (a.resources?.[resource] ?? -1)
          : sort === "activity"
            ? Number(b.taskStatus === "active") -
              Number(a.taskStatus === "active")
            : 0;
      return compare || a.name.localeCompare(b.name);
    });
}

export type SessionNode = { session: Session; children: SessionNode[] };

export function sessionTree(sessions: readonly Session[]) {
  const items = new Map(
    sessions.map((session) => [
      session.id,
      { session, children: [] } as SessionNode,
    ]),
  );
  const roots: SessionNode[] = [];
  for (const node of items.values()) {
    const parent = node.session.parentId
      ? items.get(node.session.parentId)
      : undefined;
    const ancestors = new Set([node.session.id]);
    let cursor = parent;
    while (cursor && !ancestors.has(cursor.session.id)) {
      ancestors.add(cursor.session.id);
      cursor = cursor.session.parentId
        ? items.get(cursor.session.parentId)
        : undefined;
    }
    if (parent && !cursor) parent.children.push(node);
    else roots.push(node);
  }
  return roots;
}

export type { Filter, Sort };
