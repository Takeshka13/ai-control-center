import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { isProviderSnapshot, type ProviderSnapshot } from "./providers";
import { subscribeToFeed } from "./subscribe-to-feed";

export function useProviders() {
  const [snapshot, setSnapshot] = useState<ProviderSnapshot | null>(null);
  const [error, setError] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    const stop = subscribeToFeed({
      subscribe: (receive) =>
        listen<unknown>("acc://providers/snapshot", ({ payload }) =>
          receive(payload),
        ),
      read: () => invoke<unknown>("get_providers"),
      receive: (payload) => {
        if (!isProviderSnapshot(payload)) return;
        setSnapshot((previous) =>
          previous && previous.revision >= payload.revision
            ? previous
            : payload,
        );
        window.clearTimeout(timer.current);
        timer.current = undefined;
        setRefreshing(false);
        setError(false);
      },
      onError: () => setError(true),
    });
    return () => {
      stop();
      window.clearTimeout(timer.current);
    };
  }, []);

  async function refresh() {
    setRefreshing(true);
    setError(false);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setRefreshing(false), 3500);
    try {
      await invoke("refresh_providers");
    } catch {
      window.clearTimeout(timer.current);
      setRefreshing(false);
      setError(true);
    }
  }

  return { snapshot, error, refreshing, refresh };
}
