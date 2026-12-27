import { type Corner, inRings, type Rings, slid } from "@/lib/map/rings";

/** How far `p` is from `q`. */
const far = ([px, pz]: Corner, [qx, qz]: Corner) =>
  Math.hypot(px - qx, pz - qz);

/** The point of the edge from `a` to `b` nearest `p`. */
function onEdge([px, pz]: Corner, [ax, az]: Corner, [bx, bz]: Corner): Corner {
  const [dx, dz] = [bx - ax, bz - az];
  const long = dx * dx + dz * dz;
  const along = long && ((px - ax) * dx + (pz - az) * dz) / long;
  const t = Math.min(1, Math.max(0, along));
  return [ax + t * dx, az + t * dz];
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

/** Where `p` snaps to on the borders of `shapes`: a corner within `reach`,
 * or else a point of an edge. None where no border is that near. */
export function snapTo(p: Corner, shapes: Rings[], reach: number) {
  const rings = shapes.flat();
  const corner = nearest(p, rings.flat(), reach);
  if (corner) return corner;
  return nearest(p, edgePoints(p, rings), reach);
}

/** `p`, or where it's outside the shape `rings` draw the point of their
 * border nearest it. */
export const nearestIn = (rings: Rings, p: Corner): Corner =>
  inRings(rings, p)
    ? p
    : (nearest(p, edgePoints(p, rings), Number.POSITIVE_INFINITY) ?? p);

/** `rings` moved so that whichever corner is nearest a border of `shapes`
 * is on it, or as they are where none is within `reach`. */
export function snapRings(rings: Rings, shapes: Rings[], reach: number) {
  const [best] = rings
    .flat()
    .flatMap((p) => {
      const to = snapTo(p, shapes, reach);
      return to ? [{ by: [to[0] - p[0], to[1] - p[1]] as Corner }] : [];
    })
    .sort((a, b) => Math.hypot(...a.by) - Math.hypot(...b.by));
  return best ? slid(rings, best.by) : rings;
}
