import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import {
  isSnapshot,
  latestSnapshot,
  SNAPSHOT_EVENT,
  type Interval,
  type Locale,
  type Snapshot,
  type Theme,
} from "./snapshot";

function requireSnapshot(value: unknown): Snapshot {
  if (!isSnapshot(value)) throw new Error("Unsupported application snapshot");
  return value;
}

export function useApplication() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [connectionError, setConnectionError] = useState(false);
  const [settingsError, setSettingsError] = useState(false);
  const [pending, setPending] = useState(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    async function connect() {
      try {
        const stop = await listen<unknown>(SNAPSHOT_EVENT, ({ payload }) => {
          if (active && isSnapshot(payload)) {
            setSnapshot((current) => latestSnapshot(current, payload));
          }
        });
        if (!active) {
          stop();
          return;
        }
        unlisten = stop;
        const initial = requireSnapshot(await invoke<unknown>("get_snapshot"));
        if (active) setSnapshot((current) => latestSnapshot(current, initial));
      } catch {
        if (active) setConnectionError(true);
      }
    }

    void connect();
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const locale = snapshot?.locale ?? "en";
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const theme = snapshot?.theme ?? "dark";
  useEffect(() => {
    const preference = window.matchMedia("(prefers-color-scheme: light)");
    function applyTheme() {
      document.documentElement.dataset.theme =
        theme === "system" ? (preference.matches ? "light" : "dark") : theme;
    }
    applyTheme();
    if (theme === "system") {
      preference.addEventListener("change", applyTheme);
      return () => preference.removeEventListener("change", applyTheme);
    }
  }, [theme]);

  async function save(command: string, args: Record<string, unknown>) {
    setPending(true);
    setSettingsError(false);
    try {
      const next = requireSnapshot(await invoke<unknown>(command, args));
      setSnapshot((current) => latestSnapshot(current, next));
    } catch {
      setSettingsError(true);
    } finally {
      setPending(false);
    }
  }

  return {
    snapshot,
    connectionError,
    settingsError,
    locale,
    pending,
    changeLocale: (locale: Locale) => save("set_locale", { locale }),
    changeTheme: (value: Theme) =>
      save("set_setting", { change: { key: "theme", value } }),
    changeInterval: (value: Interval) =>
      save("set_setting", { change: { key: "intervalSeconds", value } }),
  };
}
