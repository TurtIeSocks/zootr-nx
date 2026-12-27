import { along, type Edge, far, meeting } from "@/lib/map/borders";
import { type Corner, inRings, type Rings } from "@/lib/map/rings";

/** What an arrow leaves or enters. */
export interface Stand {
  /** Where its label is. */
  at: Corner;
  /** Its outline, empty for a room, which has none. */
  rings: Rings;
}

/** Where an arrow starts, and stops. */
export type Ends = [Corner, Corner];

/** An arrow's place among those between the same two parts. */
export interface Lane {
  nth: number;
  of: number;
  /** How far it bows to its right from label to label, by its length. */
  bow: number;
}

/** An arrow as it's drawn. */
export interface Run {
  ends: Ends;
  bow: number;
}

/** How far a label's arrow stops short of it, in pin radii. */
const GAP = 1.6;

/** How far an arrow over a border reaches each way, in pin radii. */
const REACH = 1.6;

/** How far apart two over one border are, in pin radii: less where the
 * border is short of room. */
const APART = [1.8, 1.2, 0.8, 0.5];

/** The arrow over the border `a` and `b` share, none where they have none.
 * It's beside the border's mark, where the plus that links the two is, and
 * may be past the end of that stretch where the zones still meet. */
function across(a: Rings, b: Rings, { nth, of }: Lane, r: number): Ends | null {
  const met = meeting(a, b);
  if (!met?.border) return null;
  const [p, q] = met.border;
  const long = far(p, q);
  const [ux, uz] = [(q[0] - p[0]) / long, (q[1] - p[1]) / long];
  /** The point `t` along the border from its mark, and `d` off it. */
  const by = (t: number, d: number): Corner => [
    met.at[0] + ux * t + uz * d,
    met.at[1] + uz * t - ux * d,
  ];
  const side = inRings(b, by(0, 0.1)) || inRings(a, by(0, -0.1)) ? 1 : -1;
  const reach = r * REACH * side;
  const crosses = (t: number) =>
    inRings(a, by(t, -reach / 4)) && inRings(b, by(t, reach / 4));
  const spots = APART.map((apart) =>
    Array.from({ length: of + 1 }, (_, i) => (i + 1) * apart * r)
      .flatMap((t) => [t, -t])
      .filter(crosses),
  ).find((all) => all.length >= of);
  const t = spots?.[nth] ?? 0;
  // Shorter where the zone is too thin for it.
  const end = (rings: Rings, d: number) =>
    [1, 1 / 2, 1 / 4]
      .map((part) => by(t, d * part))
      .find((at) => inRings(rings, at)) ?? by(t, d / 8);
  return [end(a, -reach), end(b, reach)];
}

/** How the arrow from `a` to `b` draws where nobody placed it: over the
 * border they share, or else from label to label. */
export function runOf(a: Stand, b: Stand, lane: Lane, r: number): Run {
  const over = across(a.rings, b.rings, lane, r);
  if (over) return { ends: over, bow: 0 };
  const cut = Math.min((r * GAP) / far(a.at, b.at), 0.3);
  const line: Edge = [a.at, b.at];
  return { ends: [along(line, cut), along(line, 1 - cut)], bow: lane.bow };
}

/** What an arrow's head is drawn by. */
interface Heads {
  /** A head's length. */
  size: number;
  /** One on each end, not only the last. */
  both: boolean;
}

/** What a run goes from and to, and the point it bends toward. */
export function throughOf({
  ends: [a, b],
  bow,
}: Run): [Corner, Corner, Corner] {
  const [dx, dz] = [b[0] - a[0], b[1] - a[1]];
  const by: Corner = [
    (a[0] + b[0]) / 2 - dz * bow,
    (a[1] + b[1]) / 2 + dx * bow,
  ];
  return [a, b, by];
}

/** The line and the heads of the arrow from `a` to `b` by way of `by`, as
 * SVG paths. The line stops inside the heads, whose points are at the
 * arrow's ends. */
export function pathsOf(
  [a, b, by]: [Corner, Corner, Corner],
  { size, both }: Heads,
) {
  const long = Math.min(size, far(a, b) / 3);
  const inside = (tip: Corner) => {
    const all = far(tip, by);
    return along([tip, by], all && (long * 0.8) / all);
  };
  const [sx, sz] = both ? inside(a) : a;
  const [ex, ez] = inside(b);
  return {
    line: `M${sx} ${sz}Q${by[0]} ${by[1]} ${ex} ${ez}`,
    heads: (both ? [a, b] : [b]).map((tip) => headAt(tip, by, long)).join(""),
  };
}

/** A head `long` long with its point at `tip`, away from `by`. */
function headAt(tip: Corner, by: Corner, long: number) {
  const all = far(tip, by) || 1;
  const [ux, uz] = [(tip[0] - by[0]) / all, (tip[1] - by[1]) / all];
  const [x, z] = [tip[0] - ux * long, tip[1] - uz * long];
  const half = long * 0.5;
  return `M${tip[0]} ${tip[1]}L${x - uz * half} ${z + ux * half}L${x + uz * half} ${z - ux * half}Z`;
}
