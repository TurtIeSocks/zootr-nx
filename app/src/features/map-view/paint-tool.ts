import { showZones } from "@/features/map-view/debug-layers";
import { closeRuler } from "@/features/map-view/ruler-tool";
import type { Painted, PaintMoments, PaintTool } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The 3D map's bucket, brush and eraser, to try painting a zone: nothing
 * they paint is saved. */

/** How many fills and strokes can be undone. */
const KEPT = 100;

/** How far the brush and the eraser reach, in m. */
export const REACH = { min: 0.5, max: 8, step: 0.5 };

/** Each tool's name, and what it's for. */
export const PAINTS: Record<PaintTool, { label: string; tip: string }> = {
  bucket: { label: "Bucket", tip: "Fill the ground clicked (a test)" },
  brush: { label: "Brush", tip: "Paint the ground (a test)" },
  eraser: { label: "Eraser", tip: "Rub paint off the ground (a test)" },
};

const FRESH: Omit<PaintMoments, "tool"> = {
  size: 2,
  step: 0.5,
  shore: true,
  apart: true,
  painted: new Map(),
  past: [],
};

/** The paint, while one of its tools is out. */
export const paintNow = () => useShell.getState().pages?.paint;

/** Takes `tool` out, over what the others painted. What else takes the map's
 * clicks is put away. */
export function openPaint(tool: PaintTool) {
  if (paintNow()) return setPaint({ tool });
  closeRuler();
  showZones();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: undefined,
    picks: undefined,
    pen: undefined,
    mapPick: undefined,
    paint: { ...FRESH, tool },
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

/** Keeps how it stands, for the fill or stroke about to change it. */
export function beginPaint() {
  const now = paintNow();
  if (now) setPaint({ past: [...now.past.slice(1 - KEPT), now.painted] });
}

/** Takes back the last fill or stroke that changed anything. */
export function undoPaint() {
  const now = paintNow();
  if (!now) return;
  const past = [...now.past];
  let painted = past.pop();
  while (painted === now.painted) painted = past.pop();
  if (painted) setPaint({ painted, past });
}

/** Wipes it all. */
export function wipePaint() {
  beginPaint();
  setPaint({ painted: new Map() });
}

/** How many numbers a square is. */
const SQUARE = 7;

/** `painted` with the squares of `body`, seven numbers each: itself where
 * they're all in it. */
export function withSquares(painted: Painted, body: Float32Array): Painted {
  const next = new Map(painted);
  for (let i = 0; i + SQUARE <= body.length; i += SQUARE) {
    const square = body.subarray(i, i + SQUARE);
    const [x = 0, y = 0, z = 0] = square;
    next.set(`${x} ${y} ${z}`, square);
  }
  return next.size === painted.size ? painted : next;
}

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
