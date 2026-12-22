import { commands } from "@/bindings";
import { openPart } from "@/features/map-view/rooms-data";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { call } from "@/lib/api";
import type { OutlineDraft } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** A zone's outline on the map, drawn in the shell store (hand-owned
 * places spec, C4): started from a room's card, closed on its first
 * corner, saved from the card. */

const draft = () => useShell.getState().pages?.outline;

const put = (next: OutlineDraft | undefined) =>
  useShell.setPath("pages.outline", next);

/** Starts a draft: on a saved outline, closed with its corners to drag. The
 * ruler takes the map's clicks too, so it's put away. */
export function startOutline(
  d: Omit<OutlineDraft, "points" | "closed">,
  points: [number, number][] = [],
) {
  closeRuler();
  put({ ...d, points, closed: points.length >= 3 });
}

/** Drops the draft. */
export const clearOutline = () => put(undefined);

/** Adds a corner at `p`, while the ring is open. */
export function addCorner(p: [number, number]) {
  const d = draft();
  if (d && !d.closed && !d.sorted) put({ ...d, points: [...d.points, p] });
}

/** Drops the last corner, opening a closed ring. */
export function dropCorner() {
  const d = draft();
  if (d && !d.sorted)
    put({ ...d, points: d.points.slice(0, -1), closed: false });
}

/** Closes the ring, once it has three corners. */
export function closeRing() {
  const d = draft();
  if (d && d.points.length >= 3) put({ ...d, closed: true });
}

/** Moves corner `i` to `p`. */
export function moveCorner(i: number, p: [number, number]) {
  const d = draft();
  if (d && !d.sorted)
    put({ ...d, points: d.points.map((q, j) => (j === i ? p : q)) });
}

/** Saves the closed ring on its zone, a new one added first by `name` at
 * `at`, and keeps what the save moved. A new zone's card opens. */
export async function saveOutline(
  name?: string,
  at?: [number, number, number],
) {
  const d = draft();
  if (!d?.closed) return;
  const zone =
    d.zone ??
    (await call(commands.devAddZone(d.leaf, name ?? "", at ?? [0, 0, 0])));
  const sorted = await call(
    commands.devOutlineZone(d.map, d.leaf, zone, d.points, d.floor ?? "1F"),
  );
  put({ ...d, zone, sorted });
  if (d.zone === null) openPart({ map: d.map, room: d.room, part: zone });
}
