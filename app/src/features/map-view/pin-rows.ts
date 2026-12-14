import type { Pin, Row } from "@/bindings";

/** The rows a pin speaks for, from `from` by hash: its own check, and the
 * others on its spot (`also`). */
export const rowsAt = (p: Pin, from: Map<string, Row>) =>
  [p.hash, ...(p.also ?? [])].flatMap((h) => from.get(h) ?? []);

/** The rows `pins` speak for, from `from` by hash. */
export const rowsOf = (pins: Pin[], from: Map<string, Row>) =>
  pins.flatMap((p) => rowsAt(p, from));
