export const palettes = {
  dark: "Original",
  light: "Light",
  "electric-night": "Electric Night",
  burgundy: "Burgundy",
  cyberpunk: "Cyberpunk",
  "deep-ocean": "Deep Ocean",
  emerald: "Emerald",
  inferno: "Inferno",
  "midnight-blue": "Midnight Blue",
  sakura: "Sakura",
  arctic: "Arctic",
  matcha: "Matcha",
  porcelain: "Porcelain",
} as const;

export type Palette = keyof typeof palettes;
export type Theme = Palette | "system";
export const themeIds = [
  ...(Object.keys(palettes) as Palette[]),
  "system",
] as const;

export function isTheme(value: unknown): value is Theme {
  return (
    typeof value === "string" &&
    (value === "system" || Object.hasOwn(palettes, value))
  );
}

export function themeLabel(theme: Theme, locale: "en" | "ru") {
  if (theme === "light") return locale === "ru" ? "Светлая" : "Light";
  if (theme === "system") return locale === "ru" ? "Системная" : "System";
  return palettes[theme];
}

export function resolveTheme(theme: Theme, systemLight: boolean): Palette {
  return theme === "system" ? (systemLight ? "light" : "dark") : theme;
}
