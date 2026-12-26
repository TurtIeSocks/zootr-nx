import { commands } from "@/bindings";
import { openPart, roomOf } from "@/features/map-view/rooms-data";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { call } from "@/lib/api";
import { cut, type Rings } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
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

/** Whether the map's clicks draw: the pen is out, or an outline isn't
 * saved yet. */
export function drawing() {
  const { pen, outline } = useShell.getState().pages ?? {};
  return !!pen || (!!outline && !outline.sorted);
}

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
  d: Omit<OutlineDraft, "rings" | "closed" | "past" | "sorted">,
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

/** Why a closed ring's corner stays. */
export const KEEPS_THREE = "An outline keeps at least 3 corners";

/** Changes the draft's rings, kept to undo. */
const change = (
  d: OutlineDraft,
  next: Partial<Pick<OutlineDraft, "rings" | "closed">>,
) =>
  put({
    ...d,
    ...next,
    past: [...(d.past ?? []), { rings: d.rings, closed: d.closed }],
  });

/** Undoes the draft's last change: a corner placed, moved or deleted, or
 * the ring closed. */
export function undoDraw() {
  const d = draft();
  const last = d?.past?.at(-1);
  if (d && last && !d.sorted)
    put({ ...d, ...last, past: d.past?.slice(0, -1) });
}

/** Adds a corner at `p`, while the ring is open. */
export function addCorner(p: [number, number]) {
  const d = draft();
  if (d && !d.closed && !d.sorted)
    change(d, {
      rings: [...d.rings.slice(0, -1), [...(d.rings.at(-1) ?? []), p]],
    });
}

/** Deletes corner `i` of ring `ring`. A closed ring keeps three, and the
 * one being drawn goes with its only corner. */
export function cutCorner(ring: number, i: number) {
  const d = draft();
  if (!d || d.sorted) return;
  if (d.closed || ring < d.rings.length - 1) {
    const rings = cut(d.rings, ring, i);
    if (rings) change(d, { rings });
    else toast.info(KEEPS_THREE);
    return;
  }
  const rest = d.rings.slice(0, -1);
  const left = d.rings.at(-1)?.filter((_, j) => j !== i) ?? [];
  if (left.length > 0) change(d, { rings: [...rest, left] });
  else change(d, { rings: rest, closed: rest.length > 0 });
}

/** Closes the ring, once it has three corners. */
export function closeRing() {
  const d = draft();
  if (d && (d.rings.at(-1)?.length ?? 0) >= 3) change(d, { closed: true });
}

/** Moves corner `i` of ring `ring` to `p`. A drag's `first` move is the
 * one kept to undo. */
export function moveCorner(
  ring: number,
  i: number,
  p: [number, number],
  first: boolean,
) {
  const d = draft();
  if (!d || d.sorted) return;
  const rings = d.rings.map((r, k) =>
    k === ring ? r.map((q, j) => (j === i ? p : q)) : r,
  );
  if (first) change(d, { rings });
  else put({ ...d, rings });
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
