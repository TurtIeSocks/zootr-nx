/** Runs `ask` now and every `ms` after, skipping a turn while the last is
 * still out: the game answers one question at a time, so asking faster than
 * it answers makes a line that only grows. `later` leaves out the first
 * one, for a caller that has just asked. Returns what stops it. */
export function poll(
  ask: () => Promise<unknown>,
  ms: number,
  { later = false } = {},
) {
  let out = false;
  const turn = async () => {
    if (out) return;
    out = true;
    try {
      await ask();
    } finally {
      out = false;
    }
  };
  if (!later) void turn();
  const timer = setInterval(turn, ms);
  return () => clearInterval(timer);
}
