import { beforeEach, describe } from "vitest";
import type { View3d } from "@/features/map-view/view-3d";
import type { Corner } from "@/lib/map/rings";
import { flatMap } from "@/test/map-points";

/** How high the 3D map's ground is under the pointer, in m. */
export const GROUND = 5;

/** The 3D map seen from straight above, over which screen and map points are
 * one, as on the flat one. A spot stands as high as its floor's name says. */
const VIEW: View3d = {
  follow(f) {
    f.draw(([x, , z]) => [x, z]);
    return () => {};
  },
  lay: () => ({ shape() {}, look() {}, drop() {} }),
  stand: async (_, on) => on.near ?? 0,
  spot: (cx, cy, y = GROUND) => [cx, cy, y],
  footing: (cx, cy) => [cx, cy, GROUND],
  floorAt: (y) => (y < GROUND ? "B1" : "1F"),
  metres: 1,
};

let view: View3d | null = null;

/** The map tested on now: none for the flat one. */
export const viewNow = () => view;

/** Runs `tests` on the flat map, then on the 3D one. */
export function onBothMaps(tests: () => void) {
  onMap("flat", null, tests);
  on3dMap(tests);
}

/** Runs `tests` on the 3D map alone. */
export const on3dMap = (tests: () => void) => onMap("3D", VIEW, tests);

const onMap = (name: string, on: View3d | null, tests: () => void) =>
  describe(`on the ${name} map`, () => {
    beforeEach(() => {
      view = on;
      flatMap();
    });
    tests();
  });

/** What the pointer finds at `x`, `z` of the map: as high as the ground, or
 * `y`, on the 3D one. */
export const spot = (x: number, z: number, y = GROUND): Corner =>
  view ? [x, z, y] : [x, z];

/** Where the mark `el` is of is put. */
export const placed = (el: Element) =>
  (el.closest("[transform]")?.getAttribute("transform") ?? "")
    .match(/-?[\d.]+/g)
    ?.map(Number);
