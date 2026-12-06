export const sections = [
  "dashboard",
  "task-manager",
  "time-machine",
  "scheduler",
  "passport",
  "doctor",
  "guild",
  "game-mode",
  "capture",
  "connect",
  "extensions",
  "settings",
] as const;

export type Section = (typeof sections)[number];

export function sectionFromHash(hash: string): Section {
  const slug = hash.startsWith("#/") ? hash.slice(2).split("?")[0] : "";
  return sections.find((section) => section === slug) ?? "dashboard";
}

export function sectionHref(section: Section) {
  return `#/${section}`;
}
