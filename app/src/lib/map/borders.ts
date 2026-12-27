import type { Corner, Rings } from "@/lib/map/rings";

/** Where two shapes meet on the map. */
export interface Meeting {
  at: Corner;
  /** The stretch of border they share, none where they only touch. */
  border: Edge | null;
}

/** How near two borders are to be one, in the map's units: a save rounds a
 * corner to a hundredth. */
const NEAR = 0.05;

/** A stretch of border, from one point to another. */
export type Edge = [Corner, Corner];

/** How far apart two points are. */
export const far = ([ax, az]: Corner, [bx, bz]: Corner) =>
  Math.hypot(ax - bx, az - bz);

/** The point `t` of the way along an edge. */
export const along = ([[ax, az], [bx, bz]]: Edge, t: number): Corner => [
  ax + (bx - ax) * t,
  az + (bz - az) * t,
];

const edgesOf = (rings: Rings): Edge[] =>
  rings.flatMap((ring) => ring.map((b, i): Edge => [ring.at(i - 1) ?? b, b]));

/** How far along `edge` the point of it nearest `p` is, from 0 to 1. */
function nearest([a, b]: Edge, [px, pz]: Corner) {
  const [dx, dz] = [b[0] - a[0], b[1] - a[1]];
  const long = dx * dx + dz * dz;
  const t = long && ((px - a[0]) * dx + (pz - a[1]) * dz) / long;
  return Math.min(1, Math.max(0, t));
}

const isOn = (p: Corner, edge: Edge) =>
  far(p, along(edge, nearest(edge, p))) < NEAR;

/** The stretch of edge `a` that lies on edge `b`, none where they cross,
 * touch at a point or are apart. */
function shared(a: Edge, b: Edge): Edge | null {
  const [s, t] = [nearest(a, b[0]), nearest(a, b[1])].sort((x, y) => x - y);
  const stretch: Edge = [along(a, s ?? 0), along(a, t ?? 0)];
  const lies = stretch.every((p) => isOn(p, b));
  return lies && far(...stretch) > NEAR ? stretch : null;
}

/** The least and the most of the corners' `axis`. */
const span = (rings: Rings, axis: 0 | 1) => {
  const all = rings.flat().map((p) => p[axis]);
  return [Math.min(...all), Math.max(...all)] as const;
};

/** Whether the boxes round two shapes are apart: most pairs' are. */
const apart = (a: Rings, b: Rings) =>
  ([0, 1] as const).some((axis) => {
    const [[a0, a1], [b0, b1]] = [span(a, axis), span(b, axis)];
    return a0 > b1 + NEAR || b0 > a1 + NEAR;
  });

/** Whether the boxes round two edges are: as {@link apart}, for the
 * thousands of pairs a drag asks about. */
const beyond = ([[ax, az], [bx, bz]]: Edge, [[cx, cz], [dx, dz]]: Edge) =>
  Math.min(ax, bx) > Math.max(cx, dx) + NEAR ||
  Math.min(cx, dx) > Math.max(ax, bx) + NEAR ||
  Math.min(az, bz) > Math.max(cz, dz) + NEAR ||
  Math.min(cz, dz) > Math.max(az, bz) + NEAR;

/** Where along a border a mark may go, its middle first. */
const PLACES = [1 / 2, 3 / 8, 5 / 8, 1 / 4, 3 / 4];

/** Where shapes `a` and `b` meet: on the longest stretch of border they
 * share, clear of the corners and the middles of their edges, or else at a
 * corner of one that's on the other. None where they don't. */
export function meeting(a: Rings, b: Rings): Meeting | null {
  if (apart(a, b)) return null;
  const [mine, theirs] = [edgesOf(a), edgesOf(b)];
  const [border] = mine
    .flatMap((e) =>
      theirs.flatMap((o) => {
        const stretch = beyond(e, o) ? null : shared(e, o);
        return stretch ? [stretch] : [];
      }),
    )
    .sort((x, y) => far(...y) - far(...x));
  if (border) {
    const taken = [...mine, ...theirs].flatMap((e) => [e[1], along(e, 1 / 2)]);
    const clear = (p: Corner) => Math.min(...taken.map((q) => far(p, q)));
    const at = PLACES.map((t) => along(border, t)).reduce((best, p) =>
      clear(p) > clear(best) + NEAR ? p : best,
    );
    return { at, border };
  }
  const on = (rings: Rings, edges: Edge[]) =>
    rings
      .flat()
      .find((p) => edges.some((e) => !beyond([p, p], e) && isOn(p, e)));
  const at = on(a, theirs) ?? on(b, mine);
  return at ? { at, border: null } : null;
}
