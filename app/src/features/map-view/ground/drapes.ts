import { commands, type MapShape } from "@/bindings";
import { call } from "@/lib/api";
import { type Box, inside, type Point } from "@/lib/map/levels";
import { schemeUrl } from "@/lib/platform";

/** A shape laid over the ground: its points, x, y and z each. */
export interface Draped {
  /** Its triangles, corner by corner. */
  triangles: Float32Array;
  /** The line round each of its rings. */
  borders: Float32Array[];
  /** Where its triangles lie: x, z, width and depth. */
  box: Box;
}

/** `shapes` laid over area `area`'s ground, in their order. */
export async function drape(
  area: string,
  child: boolean,
  shapes: MapShape[],
): Promise<Draped[]> {
  const made = await call(commands.mapDrape(area, child, shapes));
  const got = await fetch(schemeUrl("zootr-map", made.path));
  if (!got.ok) throw new Error("Couldn't read the shapes");
  const points = new Float32Array(await got.arrayBuffer());
  let from = 0;
  const next = (count: number) => {
    const start = from;
    from += count * 3;
    return points.subarray(start, from);
  };
  return made.shapes.map((s) => {
    const triangles = next(s.triangles * 3);
    const borders = s.borders.map(next);
    return { triangles, borders, box: boxOf(triangles) };
  });
}

function boxOf(points: Float32Array): Box {
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < points.length; i += 3) {
    const [x, z] = [points[i] ?? 0, points[i + 2] ?? 0];
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, z);
    bottom = Math.max(bottom, z);
  }
  return [left, top, right - left, bottom - top];
}

/** How far from a shape's floor a spot on the ground may be to lie on it,
 * in m: what's read back of the ground is a little off. */
const GIVE = 0.3;

/** Whether `at` lies on `draped`. */
export function covers({ triangles: t, box }: Draped, [x, y, z]: Point) {
  if (!inside(box, x, z)) return false;
  const p = (i: number) => t[i] ?? 0;
  for (let i = 0; i < t.length; i += 9) {
    const [ax, ay, az] = [p(i), p(i + 1), p(i + 2)];
    const [bx, by, bz] = [p(i + 3) - ax, p(i + 4) - ay, p(i + 5) - az];
    const [cx, cy, cz] = [p(i + 6) - ax, p(i + 7) - ay, p(i + 8) - az];
    const all = bx * cz - bz * cx;
    if (!all) continue;
    const [dx, dz] = [x - ax, z - az];
    const u = (dx * cz - dz * cx) / all;
    const v = (bx * dz - bz * dx) / all;
    if (u < 0 || v < 0 || u + v > 1) continue;
    if (Math.abs(ay + by * u + cy * v - y) <= GIVE) return true;
  }
  return false;
}
