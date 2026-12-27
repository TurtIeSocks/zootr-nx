import {
  type Corner,
  inRings,
  type Rings,
  raised,
  slid,
} from "@/lib/map/rings";

/** Eight ways to step just off a border, in m. */
const AROUND = Array.from({ length: 8 }, (_, i) => {
  const turn = (i * Math.PI) / 4;
  return [Math.cos(turn) * 0.25, Math.sin(turn) * 0.25] as const;
});

/** How far `p` is from `q`. */
const far = ([px, pz]: Corner, [qx, qz]: Corner) =>
  Math.hypot(px - qx, pz - qz);

/** The point of the edge from `a` to `b` nearest `p`, as high as the edge is
 * there. */
function onEdge([px, pz]: Corner, a: Corner, b: Corner): Corner {
  const [[ax, az, ay], [bx, bz, by]] = [a, b];
  const [dx, dz] = [bx - ax, bz - az];
  const long = dx * dx + dz * dz;
  const along = long && ((px - ax) * dx + (pz - az) * dz) / long;
  const t = Math.min(1, Math.max(0, along));
  const y =
    ay === undefined || by === undefined ? undefined : ay + t * (by - ay);
  return raised([ax + t * dx, az + t * dz], y);
}

/** The one of `points` nearest `p` and within `reach` of it, if any. */
const nearest = (p: Corner, points: Corner[], reach: number) =>
  points.reduce<Corner | null>(
    (best, q) => (far(p, q) <= (best ? far(p, best) : reach) ? q : best),
    null,
  );

/** The point of each edge of `rings` nearest `p`. */
const edgePoints = (p: Corner, rings: Rings) =>
  rings.flatMap((ring) =>
    ring.map((b, i) => onEdge(p, ring.at(i - 1) ?? b, b)),
  );

/** The point of the border of `rings` nearest `p`. */
const onBorder = (rings: Rings, p: Corner) =>
  nearest(p, edgePoints(p, rings), Number.POSITIVE_INFINITY);

/** How high the border of `rings` is where it's nearest `p`, if known. */
export const heightAt = (rings: Rings, p: Corner) => onBorder(rings, p)?.[2];

/** Where `p` snaps to on the borders of `shapes`: a corner within `reach`,
 * or else a point of an edge, as high as `p` itself is. None where no border
 * is that near. */
export function snapTo(p: Corner, shapes: Rings[], reach: number) {
  const rings = shapes.flat();
  const to =
    nearest(p, rings.flat(), reach) ?? nearest(p, edgePoints(p, rings), reach);
  return to && raised(to, p[2]);
}

/** `p`, or where it's outside the shape `rings` draw the point of their
 * border nearest it. */
export const nearestIn = (rings: Rings, p: Corner): Corner =>
  inRings(rings, p) ? p : raised(onBorder(rings, p) ?? p, p[2]);

/** A spot of the shape `rings` draw just beside `p`, a point of its border,
 * or `p` where there's none. */
export const beside = (rings: Rings, [x, z]: Corner): Corner =>
  AROUND.map(([dx, dz]): Corner => [x + dx, z + dz]).find((q) =>
    inRings(rings, q),
  ) ?? [x, z];

/** `rings` moved so that whichever corner is nearest a border of `shapes`
 * is on it, or as they are where none is within `reach`. */
export function snapRings(rings: Rings, shapes: Rings[], reach: number) {
  const [best] = rings
    .flat()
    .flatMap((p) => {
      const to = snapTo(p, shapes, reach);
      return to ? [{ by: [to[0] - p[0], to[1] - p[1]] as Corner }] : [];
    })
    .sort((a, b) => far(a.by, [0, 0]) - far(b.by, [0, 0]));
  return best ? slid(rings, best.by) : rings;
}
