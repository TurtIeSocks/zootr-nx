import { commands } from "@/bindings";
import { openPart, roomOf } from "@/features/map-view/rooms-data";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { call } from "@/lib/api";
import type { Rings } from "@/lib/map/rings";
import { useChecks } from "@/stores/checks";
import type { OutlineDraft } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** A zone's outline on the map, drawn in the shell store (hand-owned
 * places spec, C4): started from the map's Draw button, a room's card or
 * the floor zones picked, closed on its first corner, saved from the
 * card. */

const draft = () => useShell.getState().pages?.outline;

const put = (next: OutlineDraft | undefined) =>
  useShell.setPath("pages.outline", next);

/** Takes the pen out: the map's next click is a new zone's first corner
 * (draw the logic spec, 2). What else takes the map's clicks is put away. */
export function openPen() {
  closeRuler();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: undefined,
    picks: undefined,
    mapPick: undefined,
    pen: true,
  }));
}

/** Puts the pen away, with what it has drawn. */
export const closePen = () =>
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: undefined,
    pen: undefined,
  }));

/** Starts a draft: on rings already closed, with their corners to drag.
 * What else takes the map's clicks is put away. */
export function startOutline(
  d: Omit<OutlineDraft, "rings" | "closed" | "sorted">,
  rings: Rings = [],
) {
  closeRuler();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: { ...d, rings, closed: rings.length > 0 },
    picks: undefined,
    pen: undefined,
    mapPick: undefined,
  }));
}

/** Drops the draft. */
export const clearOutline = () => put(undefined);

/** Drops the draft and the floor zones picked with the card they show in,
 * once no room's is open. React's strict mode unmounts a card it has just
 * opened, and mounts it again. */
export function dropWithCard() {
  if (roomOf(useChecks.getState().picked ?? "")) return;
  dropDrawn();
}

/** Drops the draft and the floor zones picked, `map`'s alone if named. */
export function dropDrawn(map?: string) {
  const { outline, picks } = useShell.getState().pages ?? {};
  if (outline && (!map || outline.map === map)) put(undefined);
  if (picks && (!map || picks.map === map))
    useShell.setPath("pages.picks", undefined);
}

/** Adds a corner at `p`, while the ring is open. */
export function addCorner(p: [number, number]) {
  const d = draft();
  if (d && !d.closed && !d.sorted)
    put({
      ...d,
      rings: [...d.rings.slice(0, -1), [...(d.rings.at(-1) ?? []), p]],
    });
}

/** Drops the last ring's last corner, opening it, and the ring with its
 * only one. */
export function dropCorner() {
  const d = draft();
  if (!d || d.sorted) return;
  const rest = d.rings.slice(0, -1);
  const left = d.rings.at(-1)?.slice(0, -1) ?? [];
  put(
    left.length > 0
      ? { ...d, rings: [...rest, left], closed: false }
      : { ...d, rings: rest, closed: rest.length > 0 },
  );
}

/** Closes the ring, once it has three corners. */
export function closeRing() {
  const d = draft();
  if (d && (d.rings.at(-1)?.length ?? 0) >= 3) put({ ...d, closed: true });
}

/** Moves corner `i` of ring `ring` to `p`. */
export function moveCorner(ring: number, i: number, p: [number, number]) {
  const d = draft();
  if (d && !d.sorted)
    put({
      ...d,
      rings: d.rings.map((r, k) =>
        k === ring ? r.map((q, j) => (j === i ? p : q)) : r,
      ),
    });
}

/** Saves the closed rings on their zone, a new one added first by `name`
 * at `at`, and keeps what the save moved. A new zone's card opens. */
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
    commands.devOutlineZone(d.map, d.leaf, zone, d.rings, d.floor ?? "1F"),
  );
  put({ ...d, zone, sorted });
  if (d.zone === null) openPart({ map: d.map, room: d.room, part: zone });
}
