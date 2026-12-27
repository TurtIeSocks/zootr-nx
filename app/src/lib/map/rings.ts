/** A shape on the map: a ring round each stretch of its floor and each
 * hole, by corners, x and z. A point an odd number of them hold is in it. */
export type Rings = Corner[][];

/** A corner of an outline, x and z. */
export type Corner = [number, number];

/** Rings as the bindings give them, a NaN there read as `null`. */
type Raw = (number | null)[][][];

/** The bindings' rings as a shape's. */
export const ringsOf = (rings: Raw): Rings =>
  rings.map((ring) => ring.map(([x, z]) => [x ?? 0, z ?? 0]));

/** `rings` with ring `ring` as `to` makes it. */
const remade = (rings: Rings, ring: number, to: (r: Corner[]) => Corner[]) =>
  rings.map((r, k) => (k === ring ? to(r) : r));

/** `ring` with corner `i` at `p`. */
export const movedIn = (ring: Corner[], i: number, p: Corner) =>
  ring.map((q, j) => (j === i ? p : q));

/** `ring` with a corner at `p` after corner `i`. */
export const splitIn = (ring: Corner[], i: number, p: Corner) => [
  ...ring.slice(0, i + 1),
  p,
  ...ring.slice(i + 1),
];

/** `rings` with corner `i` of ring `ring` at `p`. */
export const moved = (rings: Rings, ring: number, i: number, p: Corner) =>
  remade(rings, ring, (r) => movedIn(r, i, p));

/** `rings` moved by `by`. */
export const slid = (rings: Rings, [dx, dz]: Corner): Rings =>
  rings.map((ring) => ring.map(([x, z]) => [x + dx, z + dz]));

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
export const inRings = (rings: Raw, [px, pz]: readonly [number, number]) =>
  ringsOf(rings)
    .flatMap((ring) => ring.map((b, i) => [ring.at(i - 1) ?? b, b] as const))
    .filter(
      ([[ax, az], [bx, bz]]) =>
        az > pz !== bz > pz && px < ax + ((pz - az) / (bz - az)) * (bx - ax),
    ).length %
    2 ===
  1;
