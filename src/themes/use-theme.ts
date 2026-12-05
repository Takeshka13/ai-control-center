import { useLayoutEffect, useSyncExternalStore } from "react";
import { resolveTheme, type Theme } from "./registry";

const preference = window.matchMedia("(prefers-color-scheme: light)");
const read = () => preference.matches;

function subscribe(change: () => void) {
  preference.addEventListener("change", change);
  return () => preference.removeEventListener("change", change);
}

export function useTheme(theme: Theme) {
  const systemLight = useSyncExternalStore(subscribe, read);
  const palette = resolveTheme(theme, systemLight);
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = palette;
  }, [palette]);
  return systemLight;
}
