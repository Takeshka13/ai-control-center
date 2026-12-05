export type Locale = "en" | "ru";
export type Theme = "dark" | "light" | "system";
export const intervals = [1, 2, 5, 10, 30] as const;
export type Interval = (typeof intervals)[number];

export type Snapshot = Readonly<{
  schemaVersion: 1;
  revision: number;
  locale: Locale;
  theme: Theme;
  intervalSeconds: Interval;
  settingsWritable: boolean;
}>;

export const SNAPSHOT_EVENT = "acc://app/snapshot";

export function isInterval(value: unknown): value is Interval {
  return intervals.some((interval) => interval === value);
}

export function isTheme(value: unknown): value is Theme {
  return value === "dark" || value === "light" || value === "system";
}

export function isSnapshot(value: unknown): value is Snapshot {
  if (typeof value !== "object" || value === null) return false;
  const {
    schemaVersion,
    revision,
    locale,
    theme,
    intervalSeconds,
    settingsWritable,
  } = value as Record<string, unknown>;
  return (
    schemaVersion === 1 &&
    typeof revision === "number" &&
    Number.isInteger(revision) &&
    revision >= 0 &&
    revision <= 0xffffffff &&
    (locale === "en" || locale === "ru") &&
    isTheme(theme) &&
    isInterval(intervalSeconds) &&
    typeof settingsWritable === "boolean"
  );
}

export function latestSnapshot(
  current: Snapshot | null,
  incoming: Snapshot,
): Snapshot {
  return current && current.revision >= incoming.revision ? current : incoming;
}
