type FeedOptions = {
  subscribe: (receive: (value: unknown) => void) => Promise<() => void>;
  read: () => Promise<unknown>;
  receive: (value: unknown) => void;
  onError: () => void;
};

export function subscribeToFeed({
  subscribe,
  read,
  receive,
  onError,
}: FeedOptions) {
  let active = true;
  let unsubscribe: (() => void) | undefined;

  async function connect() {
    try {
      const stop = await subscribe((value) => {
        if (active) receive(value);
      });
      if (!active) {
        stop();
        return;
      }
      unsubscribe = stop;
      const initial = await read();
      if (active) receive(initial);
    } catch {
      if (active) onError();
    }
  }

  void connect();
  return () => {
    active = false;
    unsubscribe?.();
    unsubscribe = undefined;
  };
}
