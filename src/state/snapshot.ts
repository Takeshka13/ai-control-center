export type Locale = "en" | "ru";

export type Snapshot = Readonly<{
  schemaVersion: 1;
  revision: number;
  locale: Locale;
}>;

export const SNAPSHOT_EVENT = "acc://app/snapshot";

export function isSnapshot(value: unknown): value is Snapshot {
  if (typeof value !== "object" || value === null) return false;
  const { schemaVersion, revision, locale } = value as Record<string, unknown>;
  return (
    schemaVersion === 1 &&
    typeof revision === "number" &&
    Number.isInteger(revision) &&
    revision >= 0 &&
    revision <= 0xffffffff &&
    (locale === "en" || locale === "ru")
  );
}

export function latestSnapshot(
  current: Snapshot | null,
  incoming: Snapshot,
): Snapshot {
  return current && current.revision >= incoming.revision ? current : incoming;
}
