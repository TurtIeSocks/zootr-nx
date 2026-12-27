import { toWorld } from "@/features/map-view/use-zoom";
import type { Corner, Rings } from "@/lib/map/rings";
import { snapRings, snapTo } from "@/lib/map/snap";

/** How near a border the pointer snaps to it, in pixels. */
const REACH = 10;

/** How near that is on the map under pointer event `e`, none with Alt
 * held. */
function reachOf(e: React.MouseEvent<SVGElement>) {
  if (e.altKey) return null;
  const svg = e.currentTarget.ownerSVGElement;
  const at = toWorld(svg, e.clientX, e.clientY);
  const beside = toWorld(svg, e.clientX + REACH, e.clientY);
  return at && beside && Math.abs(beside[0] - at[0]);
}

/** Where pointer event `e` over the map snaps to on `borders`, the other
 * zones' outlines. None far from them, or with Alt held. */
export function snapAt(
  e: React.MouseEvent<SVGElement>,
  p: Corner,
  borders: Rings[],
): Corner | null {
  const reach = reachOf(e);
  return reach ? snapTo(p, borders, reach) : null;
}

/** `rings`, dragged to where they are by pointer event `e`, snapped to
 * `borders` by whichever corner is nearest one, if any is near. */
export function snapAll(
  e: React.MouseEvent<SVGElement>,
  rings: Rings,
  borders: Rings[],
): Rings {
  const reach = reachOf(e);
  return reach ? snapRings(rings, borders, reach) : rings;
}
