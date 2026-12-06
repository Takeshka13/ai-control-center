const units = {
  en: ["B", "KB", "MB", "GB", "TB"],
  ru: ["Б", "КБ", "МБ", "ГБ", "ТБ"],
};
const numbers = {
  en: new Intl.NumberFormat("en", { maximumFractionDigits: 2 }),
  ru: new Intl.NumberFormat("ru", { maximumFractionDigits: 2 }),
};

export function formatBytes(value: number, locale: keyof typeof units) {
  if (!Number.isFinite(value) || value < 0) return "—";
  let unit = 0;
  while (value >= 1000 && unit < 4) {
    value /= 1000;
    unit += 1;
  }
  return `${numbers[locale].format(value)} ${units[locale][unit]}`;
}
