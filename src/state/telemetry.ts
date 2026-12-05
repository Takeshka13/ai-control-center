export type Metric<T> =
  { status: "available"; value: T } | { status: "unavailable" };

type Cpu = {
  model: Metric<string>;
  physicalCores: Metric<number>;
  logicalCores: Metric<number>;
  usagePercent: Metric<number>;
};

type Memory = {
  totalBytes: Metric<number>;
  usedBytes: Metric<number>;
  availableBytes: Metric<number>;
};

type Gpu = {
  name: Metric<string>;
  vendorId: number;
  usagePercent: Metric<number>;
  vramTotalBytes: Metric<number>;
  vramUsedBytes: Metric<number>;
};

type Disk = {
  mountPoint: string;
  totalBytes: Metric<number>;
  availableBytes: Metric<number>;
};

type Process = {
  pid: number;
  name: Metric<string>;
  cpuPercent: Metric<number>;
  memoryBytes: Metric<number>;
};

export type TelemetrySample = {
  schemaVersion: 1;
  revision: number;
  measuredAtUnixMs: Metric<number>;
  cpu: Cpu;
  memory: Memory;
  gpus: Metric<Gpu[]>;
  disks: Metric<Disk[]>;
  processes: Metric<Process[]>;
  system: {
    osVersion: Metric<string>;
    hostname: Metric<string>;
    uptimeSeconds: Metric<number>;
  };
};

export const TELEMETRY_EVENT = "acc://system/telemetry";

type Validator = (value: unknown) => boolean;

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function fields(shape: Record<string, Validator>): Validator {
  const entries = Object.entries(shape);
  return (value) =>
    record(value) && entries.every(([name, check]) => check(value[name]));
}

function metric(check: Validator): Validator {
  return (value) =>
    record(value) &&
    (value.status === "unavailable" ||
      (value.status === "available" && check(value.value)));
}

function list(check: Validator): Validator {
  return (value) => Array.isArray(value) && value.every(check);
}

const integer = (value: unknown) =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
const percent = (value: unknown) =>
  typeof value === "number" &&
  Number.isFinite(value) &&
  value >= 0 &&
  value <= 100;
const text = (value: unknown) => typeof value === "string" && value.length > 0;
const metricInteger = metric(integer);
const metricPercent = metric(percent);
const metricText = metric(text);
const format = fields({
  schemaVersion: (value) => value === 1,
  revision: (value) =>
    typeof value === "number" &&
    Number.isInteger(value) &&
    value > 0 &&
    value <= 0xffffffff,
  measuredAtUnixMs: metricInteger,
  cpu: fields({
    model: metricText,
    physicalCores: metricInteger,
    logicalCores: metricInteger,
    usagePercent: metricPercent,
  }),
  memory: fields({
    totalBytes: metricInteger,
    usedBytes: metricInteger,
    availableBytes: metricInteger,
  }),
  gpus: metric(
    list(
      fields({
        name: metricText,
        vendorId: integer,
        usagePercent: metricPercent,
        vramTotalBytes: metricInteger,
        vramUsedBytes: metricInteger,
      }),
    ),
  ),
  disks: metric(
    list(
      fields({
        mountPoint: text,
        totalBytes: metricInteger,
        availableBytes: metricInteger,
      }),
    ),
  ),
  processes: metric(
    list(
      fields({
        pid: integer,
        name: metricText,
        cpuPercent: metricPercent,
        memoryBytes: metricInteger,
      }),
    ),
  ),
  system: fields({
    osVersion: metricText,
    hostname: metricText,
    uptimeSeconds: metricInteger,
  }),
});

export function isTelemetrySample(value: unknown): value is TelemetrySample {
  return format(value);
}

export function latestTelemetry(
  current: TelemetrySample | null,
  incoming: TelemetrySample,
): TelemetrySample {
  return current && current.revision >= incoming.revision ? current : incoming;
}
