import { toWorld } from "@/features/map-view/use-zoom";
import { useView3d } from "@/features/map-view/view-3d";
import type { Corner } from "@/lib/map/rings";

/** The map's point under `(cx, cy)` of the page, by a mark `on` it: the
 * ground there in 3D, or with `y` where it would be at that height. None off
 * the map. */
export type SpotAt = (
  on: SVGElement,
  cx: number,
  cy: number,
  y?: number,
) => Corner | null;

/** What finds the pointer on the map around the caller. */
export function useSpot(): SpotAt {
  const view = useView3d();

  return (on, cx, cy, y) => {
    if (view) return view.spot(cx, cy, y);
    const p = toWorld(on.ownerSVGElement, cx, cy);
    return p && [p[0], p[1]];
  };
}
