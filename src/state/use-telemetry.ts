import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useEffectEvent, useState } from "react";
import { subscribeToFeed } from "./subscribe-to-feed";
import { appendHistory, type History } from "./telemetry-history";
import {
  isTelemetrySample,
  latestTelemetry,
  TELEMETRY_EVENT,
  type TelemetrySample,
} from "./telemetry";

export function useTelemetry(intervalSeconds: number) {
  const [{ sample, history }, setFeed] = useState<{
    sample: TelemetrySample | null;
    history: History;
  }>({
    sample: null,
    history: [],
  });
  const [failed, setFailed] = useState(false);
  const [expired, setExpired] = useState<{
    revision: number | null;
    interval: number;
  } | null>(null);

  const receive = useEffectEvent((payload: unknown) => {
    if (isTelemetrySample(payload)) {
      setFeed((current) => {
        const latest = latestTelemetry(current.sample, payload);
        return latest === current.sample
          ? current
          : {
              sample: latest,
              history: appendHistory(current.history, latest, intervalSeconds),
            };
      });
      setFailed(false);
    }
  });

  useEffect(() => {
    return subscribeToFeed({
      subscribe: (onValues) =>
        listen<unknown>(TELEMETRY_EVENT, ({ payload }) => onValues(payload)),
      read: async () => {
        const initial = await invoke<unknown>("get_telemetry");
        if (initial !== null && !isTelemetrySample(initial))
          throw new Error("Unsupported telemetry");
        return initial;
      },
      receive: (payload) => receive(payload),
      onError: () => setFailed(true),
    });
  }, []);

  const revision = sample?.revision ?? null;
  useEffect(() => {
    const timer = window.setTimeout(
      () => setExpired({ revision, interval: intervalSeconds }),
      Math.max(6, intervalSeconds * 3) * 1000,
    );
    return () => window.clearTimeout(timer);
  }, [revision, intervalSeconds]);

  const stale =
    expired?.revision === revision && expired.interval === intervalSeconds;
  const status =
    failed || (stale && !sample)
      ? "unavailable"
      : stale
        ? "stale"
        : sample
          ? "live"
          : "waiting";
  return { sample, history, status } as const;
}
