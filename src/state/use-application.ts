import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { subscribeToFeed } from "./subscribe-to-feed";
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
    return subscribeToFeed({
      subscribe: (receive) =>
        listen<unknown>(SNAPSHOT_EVENT, ({ payload }) => receive(payload)),
      read: async () => requireSnapshot(await invoke<unknown>("get_snapshot")),
      receive: (payload) => {
        if (isSnapshot(payload)) {
          setSnapshot((current) => latestSnapshot(current, payload));
          setConnectionError(false);
        }
      },
      onError: () => setConnectionError(true),
    });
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
