/** A shape on the map: a ring round each stretch of its floor and each
 * hole, by corners, x and z. A point an odd number of them hold is in it. */
export type Rings = Corner[][];

/** A corner of an outline: x and z, then about how high it is, where that's
 * known. */
export type Corner = [x: number, z: number, y?: number];

/** Rings as the bindings give them, a NaN there read as `null`. */
type Raw = (number | null | undefined)[][][];

/** `p` at height `y`, or at none known. */
export const raised = ([x, z]: Corner, y: number | null | undefined): Corner =>
  y === null || y === undefined ? [x, z] : [x, z, y];

/** The bindings' rings as a shape's, each corner as high as `heights` says,
 * where it does. */
export const ringsOf = (
  rings: Raw,
  heights?: (number | null)[][] | null,
): Rings =>
  rings.map((ring, k) =>
    ring.map(([x, z], i) => raised([x ?? 0, z ?? 0], heights?.[k]?.[i])),
  );

/** `p` seen from above. */
export const flat = ([x, z]: Corner): [number, number] => [x, z];

/** `rings` as the bindings take them: x and z, and the heights apart. */
export const partsOf = (rings: Rings) => ({
  rings: rings.map((ring) => ring.map(flat)),
  heights: rings.map((ring) => ring.map(([, , y]) => y ?? null)),
});

/** `rings` with ring `ring` as `to` makes it. */
const remade = (rings: Rings, ring: number, to: (r: Corner[]) => Corner[]) =>
  rings.map((r, k) => (k === ring ? to(r) : r));

/** `ring` with corner `i` at `p`, as high as it was where `p` doesn't say. */
export const movedIn = (ring: Corner[], i: number, p: Corner) =>
  ring.map((q, j) => (j === i ? raised(p, p[2] ?? q[2]) : q));

/** `ring` with a corner at `p` after corner `i`. */
export const splitIn = (ring: Corner[], i: number, p: Corner) => [
  ...ring.slice(0, i + 1),
  p,
  ...ring.slice(i + 1),
];

/** `rings` with corner `i` of ring `ring` at `p`. */
export const moved = (rings: Rings, ring: number, i: number, p: Corner) =>
  remade(rings, ring, (r) => movedIn(r, i, p));

/** `rings` moved by `by`, each corner as high as it was. */
export const slid = (rings: Rings, [dx, dz]: Corner): Rings =>
  rings.map((ring) => ring.map(([x, z, y]) => raised([x + dx, z + dz], y)));

/** How far `to` is moved from `from`, or none where it isn't the same shape
 * elsewhere: a corner moved, came or went. */
export function slideOf(from: Rings, to: Rings): Corner | null {
  const [a, b] = [from.flat(), to.flat()];
  const [[ax, az] = [0, 0], [bx, bz] = [0, 0]] = [a[0], b[0]];
  const by: Corner = [bx - ax, bz - az];
  const same = a.every(([x, z], i) => {
    const [tx, tz] = b[i] ?? [Number.NaN, Number.NaN];
    return Math.hypot(tx - x - by[0], tz - z - by[1]) < 0.01;
  });
  return same && a.length === b.length ? by : null;
}

/** `rings` with a corner at `p` after corner `i` of ring `ring`. */
export const split = (rings: Rings, ring: number, i: number, p: Corner) =>
  remade(rings, ring, (r) => splitIn(r, i, p));

/** `rings` without corner `i` of ring `ring`, none where that's one of the
 * three a closed ring keeps. */
export const cut = (rings: Rings, ring: number, i: number): Rings | null =>
  (rings[ring]?.length ?? 0) > 3
    ? remade(rings, ring, (r) => r.filter((_, j) => j !== i))
    : null;

/** Whether `p` is in the shape `rings` draw. */
export const inRings = (rings: Raw, [px, pz]: Readonly<Corner>) =>
  ringsOf(rings)
    .flatMap((ring) => ring.map((b, i) => [ring.at(i - 1) ?? b, b] as const))
    .filter(
      ([[ax, az], [bx, bz]]) =>
        az > pz !== bz > pz && px < ax + ((pz - az) / (bz - az)) * (bx - ax),
    ).length %
    2 ===
  1;
