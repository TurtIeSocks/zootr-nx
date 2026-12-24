/** A shape on the map: a ring round each stretch of its floor and each
 * hole, by corners, x and z. A point an odd number of them hold is in it. */
export type Rings = [number, number][][];

/** Rings as the bindings give them, a NaN there read as `null`. */
type Raw = (number | null)[][][];

/** The bindings' rings as a shape's. */
export const ringsOf = (rings: Raw): Rings =>
  rings.map((ring) => ring.map(([x, z]) => [x ?? 0, z ?? 0]));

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
