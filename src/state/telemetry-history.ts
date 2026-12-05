import type { TelemetrySample } from "./telemetry";

export const historyWindowMs = 60_000;
const maxPoints = 61;

export type HistoryPoint = {
  timestamp: number;
  intervalMs: number;
  revision: number;
  cpu: number | null;
  ram: number | null;
};

export type History = readonly HistoryPoint[];
export type Series = "cpu" | "ram";

export function appendHistory(
  previous: History,
  sample: TelemetrySample,
  intervalSeconds: number,
): History {
  if (sample.measuredAtUnixMs.status === "unavailable") return previous;
  const timestamp = sample.measuredAtUnixMs.value;
  const last = previous.at(-1);
  if (last && sample.revision <= last.revision) return previous;
  const points = last && timestamp < last.timestamp ? [] : previous;
  const { usedBytes, totalBytes } = sample.memory;

  return [
    ...points
      .slice(-(maxPoints - 1))
      .filter((point) => point.timestamp >= timestamp - historyWindowMs),
    {
      timestamp,
      intervalMs: intervalSeconds * 1000,
      revision: sample.revision,
      cpu:
        sample.cpu.usagePercent.status === "available"
          ? sample.cpu.usagePercent.value
          : null,
      ram:
        usedBytes.status === "available" &&
        totalBytes.status === "available" &&
        totalBytes.value > 0 &&
        usedBytes.value <= totalBytes.value
          ? (usedBytes.value / totalBytes.value) * 100
          : null,
    },
  ];
}

export function chartSegments(history: History, series: Series) {
  const end = history.at(-1)?.timestamp;
  if (end === undefined) return [];
  const start = end - historyWindowMs;
  const segments: { x: number; percent: number }[][] = [];
  let segment: { x: number; percent: number }[] | undefined;
  let previous: HistoryPoint | undefined;

  for (const point of history) {
    const percent = point[series];
    if (percent === null) {
      segment = undefined;
    } else {
      if (
        !segment ||
        (previous &&
          (point.revision !== previous.revision + 1 ||
            point.timestamp - previous.timestamp >
              Math.max(point.intervalMs, previous.intervalMs) * 1.5 + 250))
      ) {
        segment = [];
        segments.push(segment);
      }
      segment.push({ x: (point.timestamp - start) / historyWindowMs, percent });
    }
    previous = point;
  }
  return segments;
}
