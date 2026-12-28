import { commands, type MapShape, type MapShown } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { GIVE } from "@/features/map-view/view-3d";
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

/** How many shapes are kept, the oldest dropped first. */
const KEPT = 200;

/** The shapes laid over the last ground asked about, each by its JSON: one
 * asked for again while it's laid out, or shown again, isn't laid out
 * twice. */
let kept = { ground: "", shapes: new Map<string, Promise<Draped>>() };

/** `shapes` laid over area `area`'s ground while `shown`, in their order.
 * The map says so while it goes on: a river's zones take seconds. */
export async function drape(
  area: string,
  shown: MapShown,
  shapes: MapShape[],
): Promise<Draped[]> {
  const ground = JSON.stringify([area, shown]);
  if (kept.ground !== ground) kept = { ground, shapes: new Map() };
  const had = kept.shapes;
  const asked = shapes.map((s) => [JSON.stringify(s), s] as const);
  const fresh = [...new Map(asked.filter(([key]) => !had.has(key)))];
  if (fresh.length > 0) {
    const made = atWork("Drawing the zones", () =>
      layOut(
        area,
        shown,
        fresh.map(([, s]) => s),
      ),
    );
    fresh.forEach(([key], i) => {
      const one = made.then((all) => all[i] as Draped);
      had.set(key, one);
      // One that failed is asked for again next time.
      one.catch(() => had.get(key) === one && had.delete(key));
    });
  }
  const answer = Promise.all(
    asked.map(([key]) => had.get(key) as Promise<Draped>),
  );
  for (const key of [...had.keys()].slice(0, Math.max(had.size - KEPT, 0)))
    had.delete(key);
  return answer;
}

/** Has the backend lay `shapes` out. */
async function layOut(
  area: string,
  shown: MapShown,
  shapes: MapShape[],
): Promise<Draped[]> {
  const made = await call(commands.mapDrape(area, shown, shapes));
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
