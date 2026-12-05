import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import {
  isSnapshot,
  latestSnapshot,
  SNAPSHOT_EVENT,
  type Locale,
  type Snapshot,
} from "./snapshot";

function requireSnapshot(value: unknown): Snapshot {
  if (!isSnapshot(value)) throw new Error("Unsupported application snapshot");
  return value;
}

export function useApplication() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [connectionError, setConnectionError] = useState(false);
  const [localeError, setLocaleError] = useState(false);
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

  async function changeLocale(nextLocale: Locale) {
    setPending(true);
    setLocaleError(false);
    try {
      const next = requireSnapshot(
        await invoke<unknown>("set_locale", { locale: nextLocale }),
      );
      setSnapshot((current) => latestSnapshot(current, next));
    } catch {
      setLocaleError(true);
    } finally {
      setPending(false);
    }
  }

  return {
    snapshot,
    connectionError,
    localeError,
    locale,
    pending,
    changeLocale,
  };
}
