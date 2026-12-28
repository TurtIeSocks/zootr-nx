import type { MapDrafts } from "@/bindings";
import {
  NO_PAINT,
  paintNow,
  setPaint,
  withSquares,
} from "@/features/map-view/paint-tool";
import type {
  Draft,
  DraftCut,
  Painted,
  PaintMoments,
} from "@/stores/moments-pages";

/** The 3D map's draft zones: the whole map's ground, cut up. */

/** How many numbers a square is, and how many squares are in 1 m². */
const SQUARE = 7;
const PER_M2 = 4;

/** The floor most of `squares` are on, as `floorAt` says of a height. */
function floorOf(squares: Painted, floorAt: (y: number) => string | null) {
  const on = new Map<string | null, number>();
  for (const [, y = 0] of squares.values()) {
    const floor = floorAt(y);
    on.set(floor, (on.get(floor) ?? 0) + 1);
  }
  return [...on].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null;
}

/** `body` as the drafts `each` cuts it into, each on the dungeon floor
 * `floorAt` says its heights are. */
export function draftsOf(
  each: MapDrafts["each"],
  body: Float32Array,
  floorAt: (y: number) => string | null = () => null,
): Draft[] {
  let from = 0;
  return each.map(({ size, holds }) => {
    const to = from + size * SQUARE;
    const { painted } = withSquares(NO_PAINT, body.slice(from, to));
    from = to;
    return { squares: painted, holds, floor: floorOf(painted, floorAt) };
  });
}

/** How `paint` would cut drafts now. */
export const cutOf = ({
  step,
  shore,
  apart,
  fill,
  jumps,
}: PaintMoments): DraftCut => ({ step, shore, apart, fill, jumps });

/** Whether drafts cut now would come out as the ones there are. */
export const draftsFresh = ({ cut, ...now }: PaintMoments) =>
  cut?.step === now.step &&
  cut.shore === now.shore &&
  cut.apart === now.apart &&
  cut.fill === now.fill &&
  cut.jumps === now.jumps;

/** Drops the drafts, and stops any being worked out: they're of another
 * ground. */
export const dropDrafts = () => setPaint({ drafts: undefined, cut: undefined });

/** Marks the drafts as cut round zones that have changed since. */
export function staleDrafts() {
  if (paintNow()?.cut?.apart) setPaint({ cut: undefined });
}

/** Those of `drafts` mostly where `drawn` says the map draws ground: the rest
 * is scenery round it. */
export const onMap = (
  drafts: Draft[],
  drawn: (x: number, z: number) => boolean,
) =>
  drafts.filter(({ squares }) => {
    let on = 0;
    for (const [x = 0, , z = 0] of squares.values()) if (drawn(x, z)) on++;
    return on * 2 > squares.size;
  });

/** Shows the drafts on dungeon floor `floor` alone, or with none all of
 * them. Those picked on another are put back. */
export function draftsOn(floor: string | null) {
  const now = paintNow();
  if (!now || now.floor === floor) return;
  const away = (now.drafts ?? []).filter(
    (d) => floor && d.floor !== floor && picked(now.painted, d),
  );
  if (away.length === 0) return setPaint({ floor });
  const painted = new Map(now.painted);
  for (const d of away) for (const key of d.squares.keys()) painted.delete(key);
  setPaint({ floor, painted, past: [] });
}

/** Those of `paint`'s drafts on the floor shown and big enough to show. */
export const draftsShown = ({
  drafts = [],
  least,
  full,
  floor,
}: Pick<PaintMoments, "drafts" | "least" | "full" | "floor">) =>
  drafts.filter(
    (d) =>
      d.squares.size >= least * PER_M2 &&
      (d.holds > 0 || !full) &&
      (!floor || d.floor === floor),
  );

/** How far from a draft's square a click may be, in m: across and up. */
const NEAR = { across: 0.5, up: 0.6 };

/** The draft shown at `p`. */
function draftAt(paint: PaintMoments, p: readonly number[]) {
  const [px = 0, py = 0, pz = 0] = p;
  const over = ([x = 0, y = 0, z = 0]: Float32Array) =>
    Math.max(Math.abs(x - px), Math.abs(z - pz)) <= NEAR.across &&
    Math.abs(y - py) <= NEAR.up;
  return draftsShown(paint).find((d) => [...d.squares.values()].some(over));
}

/** Whether `draft` is picked: its squares are painted. */
const picked = (painted: Painted, { squares }: Draft) => {
  const [key] = squares.keys();
  return key !== undefined && painted.get(key) === squares.get(key);
};

/** Picks the draft at `p`, or puts it back. Returns whether there's one. */
export function pickDraft(p: readonly number[]) {
  const now = paintNow();
  const draft = now && draftAt(now, p);
  if (!draft) return false;
  const painted = new Map(now.painted);
  const had = picked(painted, draft);
  for (const [key, square] of draft.squares)
    if (!had) painted.set(key, painted.get(key) ?? square);
    else if (painted.get(key) === square) painted.delete(key);
  setPaint({ painted, past: [...now.past, now.painted] });
  return true;
}

/** Makes one draft of those picked, or with `drop` takes them away. */
export function joinDrafts(drop = false) {
  const now = paintNow();
  if (!now?.drafts || now.painted.size === 0) return;
  const first = now.drafts.find((d) => picked(now.painted, d));
  const rest = now.drafts.filter((d) => !picked(now.painted, d));
  // What's joined by hand is kept whatever's on it.
  const joined = {
    squares: now.painted,
    holds: 1,
    floor: first?.floor ?? null,
  };
  const drafts = drop ? rest : [joined, ...rest];
  setPaint({ drafts, painted: NO_PAINT, past: [] });
}
