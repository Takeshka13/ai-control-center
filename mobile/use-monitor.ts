import { useEffect, useState } from "react";
import {
  backoff,
  newer,
  parseFrame,
  readEvents,
  type Frame,
} from "./connection";

export function request(path: string, signal: AbortSignal, payload?: object) {
  return fetch(`/api/${path}`, {
    signal,
    cache: "no-store",
    headers: payload
      ? { "x-acc-client": "1", "Content-Type": "application/json" }
      : { "x-acc-client": "1" },
    ...(payload ? { method: "POST", body: JSON.stringify(payload) } : {}),
  });
}

export async function shortRequest(
  path: string,
  signal?: AbortSignal,
  payload?: object,
) {
  const controller = new AbortController();
  const cancel = () => controller.abort();
  if (signal?.aborted) cancel();
  signal?.addEventListener("abort", cancel, { once: true });
  const timer = setTimeout(cancel, 6000);
  try {
    const response = await request(path, controller.signal, payload);
    const body = response.headers
      .get("content-type")
      ?.startsWith("application/json")
      ? ((await response.json()) as unknown)
      : null;
    return { status: response.status, ok: response.ok, body };
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", cancel);
  }
}

export function useMonitor(enabled: boolean, expire: () => void) {
  const [frame, setFrame] = useState<Frame | null>(null);
  const [state, setState] = useState<"connecting" | "live" | "lost">(
    "connecting",
  );
  const [lostAt, setLostAt] = useState<number>();
  const [clock, setClock] = useState<{ at: number; ref: number }>();
  const [tick, setTick] = useState(() => performance.now());

  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let failures = 0;
    let lost = false;
    let retry: ReturnType<typeof setTimeout>;
    let deadline: ReturnType<typeof setTimeout>;
    let transport: AbortController;
    const timer = setInterval(() => setTick(performance.now()), 1000);

    async function open() {
      transport = new AbortController();
      const watch = () => {
        clearTimeout(deadline);
        deadline = setTimeout(() => transport.abort(), 13_000);
      };
      watch();
      try {
        const response = await request("events", transport.signal);
        if (response.status === 401) {
          setFrame(null);
          setState("connecting");
          setClock(undefined);
          expire();
          return;
        }
        if (!response.ok || !response.body)
          throw new Error("Stream unavailable");
        await readEvents(response.body, (name, value) => {
          if (!active) return;
          if (name === "sample") {
            const incoming = parseFrame(value);
            if (!incoming) throw new Error("Unsupported frame");
            setFrame((current) =>
              newer(current, incoming) ? incoming : current,
            );
          } else if (name !== "heartbeat") return;
          const at = (value as { sentAt?: number } | null)?.sentAt;
          if (typeof at !== "number" || !Number.isFinite(at))
            throw new Error("Invalid clock");
          watch();
          const ref = performance.now();
          setClock({ at, ref });
          setTick(ref);
          setState("live");
          failures = 0;
          lost = false;
        });
      } catch {
        // An aborted request, malformed stream or failed connection follows the same backoff.
      } finally {
        clearTimeout(deadline);
      }
      if (!active) return;
      if (!lost) setLostAt(Date.now());
      lost = true;
      setState("lost");
      retry = setTimeout(open, backoff(failures++));
    }
    void open();
    return () => {
      active = false;
      clearTimeout(retry);
      clearTimeout(deadline);
      clearInterval(timer);
      transport?.abort();
    };
  }, [enabled, expire]);

  return {
    frame,
    state,
    lostAt,
    serverNow: clock && clock.at + Math.max(0, tick - clock.ref),
  };
}
