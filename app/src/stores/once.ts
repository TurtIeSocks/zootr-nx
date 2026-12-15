/** `start` run once, however often `init` is called, until `stop`. `start`
 * resolves to what undoes it. One that fails runs again on the next
 * `init`. A start after a stop waits for the stopped one's undo, so a late
 * undo never undoes what the new start did. */
export function once(start: () => Promise<() => void>) {
  let running: Promise<() => void> | undefined;
  /** The last stop's undo, done or not. */
  let stopped: Promise<void> = Promise.resolve();
  return {
    init: async () => {
      if (!running) {
        // A start that fails after a stop and a new start leaves the new
        // one be.
        const started: Promise<() => void> = stopped
          .then(start)
          .catch((e: unknown) => {
            if (running === started) running = undefined;
            throw e;
          });
        running = started;
      }
      await running;
    },
    stop: () => {
      if (running) stopped = running.then((undo) => undo()).catch(() => {});
      running = undefined;
    },
  };
}
