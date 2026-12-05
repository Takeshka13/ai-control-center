import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import {
  isTelemetrySample,
  latestTelemetry,
  TELEMETRY_EVENT,
  type TelemetrySample,
} from "./telemetry";

export function useTelemetry(intervalSeconds: number) {
  const [sample, setSample] = useState<TelemetrySample | null>(null);
  const [failed, setFailed] = useState(false);
  const [expired, setExpired] = useState<{
    revision: number | null;
    interval: number;
  } | null>(null);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    function receive(payload: unknown) {
      if (active && isTelemetrySample(payload)) {
        setSample((current) => latestTelemetry(current, payload));
        setFailed(false);
      }
    }

    async function subscribe() {
      try {
        const stop = await listen<unknown>(TELEMETRY_EVENT, ({ payload }) =>
          receive(payload),
        );
        if (!active) {
          stop();
          return;
        }
        unlisten = stop;
        const initial = await invoke<unknown>("get_telemetry");
        if (initial !== null && !isTelemetrySample(initial))
          throw new Error("Unsupported telemetry");
        receive(initial);
      } catch {
        if (active) setFailed(true);
      }
    }

    void subscribe();
    return () => {
      active = false;
      unlisten?.();
    };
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
  return { sample, status } as const;
}
