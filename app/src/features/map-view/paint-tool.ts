import { showZones } from "@/features/map-view/debug-layers";
import { closeRuler, NO_TOOL } from "@/features/map-view/ruler-tool";
import { GIVE } from "@/features/map-view/view-3d";
import type {
  Painted,
  PaintMoments,
  PaintPicks,
  PaintTool,
} from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** The 3D map's bucket, brush and eraser: what they paint is a new zone's
 * ground, or a change to the zone picked (map in 3D spec, 4). */

/** How many fills and strokes can be undone. */
const KEPT = 100;

/** How far the brush and the eraser reach, in m. */
export const REACH = { min: 0.5, max: 8, step: 0.5 };

/** Each tool's name, and what it's for. */
export const PAINTS: Record<PaintTool, { label: string; tip: string }> = {
  auto: { label: "Auto paint", tip: "Draft zones over the whole map" },
  gaps: {
    label: "Close gaps",
    tip: "Grow the zones until they meet edge to edge",
  },
  bucket: {
    label: "Bucket",
    tip: "Fill the ground clicked to make a zone of it",
  },
  brush: { label: "Brush", tip: "Paint a zone on the ground" },
  eraser: { label: "Eraser", tip: "Rub paint off the ground" },
};

/** No paint, one map so nothing redraws for it. */
export const NO_PAINT: Painted = new Map();

/** How wide a gap between zones is closed until the slider says, in m: what
 * a join fills too. */
export const GAP = 3;

/** The paint, while one of its tools is out. */
export const paintNow = () => useShell.getState().pages?.paint;

/** Takes `tool` out, over what the others painted. What else takes the map's
 * clicks is put away. Close gaps is about every zone, so it starts over. */
export function openPaint(tool: PaintTool) {
  if (paintNow() && tool !== "gaps")
    return setPaint({ tool, drafting: undefined });
  take({ ...useUi.getState().mapPaint, tool, painted: NO_PAINT, past: [] });
}

/** Takes `paint` up again after an undo of its save, as the card is set now. */
export const reopenPaint = (paint: PaintMoments) =>
  take({
    ...paint,
    ...useUi.getState().mapPaint,
    saving: undefined,
    undone: true,
  });

function take(paint: PaintMoments) {
  closeRuler();
  showZones();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    ...NO_TOOL,
    picks: undefined,
    paint,
  }));
}

/** Puts it away, with what it painted. */
export function closePaint() {
  if (paintNow()) useShell.setPath("pages.paint", undefined);
}

/** Changes what the tool does. */
export function setPaint(to: Partial<PaintMoments>) {
  const now = paintNow();
  if (now) useShell.setPath("pages.paint", { ...now, ...to });
}

/** Changes what's picked on the card, for the next tool taken out too. */
export function pickPaint(to: Partial<PaintPicks>) {
  useUi.setPath("mapPaint", { ...useUi.getState().mapPaint, ...to });
  setPaint(to);
}

/** Whether `paint` is anything to save: a new zone's ground, or a change to
 * the one picked. */
export const paintChanged = ({ zone, base, painted }: PaintMoments) =>
  painted.size > 0 && (zone ? !!base && painted !== base : true);

/** Has the paint be on the ground `on`: what's on another is wiped. */
export function paintOn(on: string) {
  if (paintNow()?.on !== on) paintOf(undefined, { on });
}

/** Starts over on `zone`, or on a new one. */
export const paintOf = (
  zone: PaintMoments["zone"],
  more: Partial<PaintMoments> = {},
) =>
  setPaint({
    painted: NO_PAINT,
    past: [],
    base: undefined,
    undone: undefined,
    zone,
    ...more,
  });

/** Shows the ground of `zone` painted, under what's painted already. */
export function setBase(zone: PaintMoments["zone"], body: Float32Array) {
  const now = paintNow();
  if (!now || now.zone !== zone) return;
  const base = withSquares(NO_PAINT, body).painted;
  const early = now.base ? [] : [...now.painted.values()];
  const painted = early.reduce((all, s) => withSquares(all, s).painted, base);
  setPaint({ base, painted, past: painted === base ? [] : [base] });
}

/** Asks for the paint's save, if there's anything to. */
export function askSave() {
  const now = paintNow();
  if (now && !now.saving && paintChanged(now)) setPaint({ saving: true });
}

/** Keeps how it stands, for the fill or stroke about to change it. */
export function beginPaint() {
  const now = paintNow();
  if (!now) return;
  const past = [...now.past.slice(1 - KEPT), now.painted];
  setPaint({ past, undone: undefined });
}

/** Takes back the last fill or stroke that changed anything. */
export function undoPaint() {
  const now = paintNow();
  if (!now) return;
  const past = [...now.past];
  let painted = past.pop();
  while (painted === now.painted) painted = past.pop();
  if (painted) setPaint({ painted, past, undone: undefined });
}

/** Wipes it all. */
export function wipePaint() {
  beginPaint();
  setPaint({ painted: NO_PAINT });
}

/** How many numbers a square is. */
const SQUARE = 7;

/** `painted` with the squares of `body`, seven numbers each: itself where
 * they're all in it. A zone has one floor at a spot, so squares over or
 * under one painted already are `left` out, and counted. */
export function withSquares(painted: Painted, body: Float32Array) {
  const next = new Map(painted);
  let left = 0;
  for (let i = 0; i + SQUARE <= body.length; i += SQUARE) {
    const square = body.subarray(i, i + SQUARE);
    const [x = 0, y = 0, z = 0] = square;
    const key = `${x} ${z}`;
    const had = next.get(key);
    if (!had) next.set(key, square);
    else if (Math.abs((had[1] ?? 0) - y) > GIVE) left++;
  }
  return { painted: next.size === painted.size ? painted : next, left };
}

/** `count` squares in m²: one is half a metre wide. */
export const metresOf = (count: number) => `${Math.ceil(count / 4)} m²`;

/** How far above or below the eraser a square still goes, in m. */
const DEEP = 2;

/** `painted` without what's within `size` of the line from `a` to `b`. */
export function without(
  painted: Painted,
  a: readonly number[],
  b: readonly number[],
  size: number,
): Painted {
  const [ax = 0, ay = 0, az = 0] = a;
  const [bx = 0, by = 0, bz = 0] = b;
  const [dx, dy, dz] = [bx - ax, by - ay, bz - az];
  const long = dx * dx + dz * dz;
  const next = new Map(painted);
  for (const [key, [x = 0, y = 0, z = 0]] of painted) {
    const along = long ? ((x - ax) * dx + (z - az) * dz) / long : 0;
    const t = Math.min(Math.max(along, 0), 1);
    const near = Math.hypot(ax + dx * t - x, az + dz * t - z) <= size;
    if (near && Math.abs(ay + dy * t - y) <= DEEP) next.delete(key);
  }
  return next.size === painted.size ? painted : next;
}

/** The middle of the square of `body` nearest `p` seen from above. */
export function nearestOf(body: Float32Array, p: readonly number[]) {
  const [px = 0, , pz = 0] = p;
  let best: [number, number, number] | null = null;
  let least = Number.POSITIVE_INFINITY;
  for (let i = 0; i + SQUARE <= body.length; i += SQUARE) {
    const [x = 0, y = 0, z = 0] = body.subarray(i, i + 3);
    const off = Math.hypot(x - px, z - pz);
    if (off < least) [least, best] = [off, [x, y, z]];
  }
  return best;
}
