import { showZones } from "@/features/map-view/debug-layers";
import { roomOf } from "@/features/map-view/rooms-data";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { type Corner, movedIn, splitIn } from "@/lib/map/rings";
import { useChecks } from "@/stores/checks";
import type { OutlineDraft } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** A zone's outline while it's drawn on the map, in the shell store
 * (hand-owned places spec, C4): started from the map's Draw button or a
 * room's card, and saved once it closes on its first corner. */

const draft = () => useShell.getState().pages?.outline;

const put = (next: OutlineDraft | undefined) =>
  useShell.setPath("pages.outline", next);

/** Whether the map's clicks draw: the pen is out, or an outline is being
 * drawn. */
export function drawing() {
  const { pen, outline } = useShell.getState().pages ?? {};
  return !!pen || !!outline;
}

/** Takes the pen out: the map's next click is a new zone's first corner
 * (draw the logic spec, 2). What else takes the map's clicks is put away. */
export function openPen() {
  closeRuler();
  showZones();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: undefined,
    picks: undefined,
    joins: undefined,
    mapPick: undefined,
    paint: undefined,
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

/** Starts a draft with no corner yet, or takes one up again. What else
 * takes the map's clicks is put away. */
export function startOutline(
  d: Omit<OutlineDraft, "ring"> & { ring?: Corner[] },
) {
  closeRuler();
  showZones();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: { ring: [], ...d },
    picks: undefined,
    joins: undefined,
    pen: undefined,
    mapPick: undefined,
    paint: undefined,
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

/** Changes the draft's ring, kept to undo. A drag's `first` move is the one
 * kept. */
function change(to: (ring: Corner[]) => Corner[], first = true) {
  const d = draft();
  if (!d || d.saving) return;
  const past = first ? [...(d.past ?? []), d.ring] : d.past;
  put({ ...d, ring: to(d.ring), past, future: undefined });
}

/** Undoes the draft's last change: a corner placed, moved or deleted. */
export function undoDraw() {
  const d = draft();
  const last = d?.past?.at(-1);
  if (!d || !last || d.saving) return;
  const future = [...(d.future ?? []), d.ring];
  put({ ...d, ring: last, past: d.past?.slice(0, -1), future });
}

/** Makes the draft's last change undone again. Returns whether what comes
 * next is its save. */
export function redoDraw() {
  const d = draft();
  const next = d?.future?.at(-1);
  if (!d || !next || d.saving) return false;
  if (next === "saved") return true;
  const past = [...(d.past ?? []), d.ring];
  put({ ...d, ring: next, past, future: d.future?.slice(0, -1) });
  return false;
}

/** Adds a corner at `p` to the end of the ring. */
export const addCorner = (p: Corner) => change((ring) => [...ring, p]);

/** Adds a corner at `p` after corner `i`. */
export const splitCorner = (i: number, p: Corner) =>
  change((ring) => splitIn(ring, i, p));

/** Moves corner `i` to `p`, a drag's `first` move or a later one. */
export const moveCorner = (i: number, p: Corner, first: boolean) =>
  change((ring) => movedIn(ring, i, p), first);

/** Deletes corner `i`. */
export const cutCorner = (i: number) =>
  change((ring) => ring.filter((_, j) => j !== i));
