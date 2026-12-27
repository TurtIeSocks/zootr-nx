import { toWorld } from "@/features/map-view/use-zoom";
import type { Corner, Rings } from "@/lib/map/rings";
import { snapTo } from "@/lib/map/snap";

/** How near a border the pointer snaps to it, in pixels. */
const REACH = 10;

/** Where pointer event `e` over the map snaps to on `borders`, the other
 * zones' outlines. None far from them, or with Alt held. */
export function snapAt(
  e: React.MouseEvent<SVGElement>,
  p: Corner,
  borders: Rings[],
): Corner | null {
  if (e.altKey) return null;
  const svg = e.currentTarget.ownerSVGElement;
  const beside = toWorld(svg, e.clientX + REACH, e.clientY);
  return beside && snapTo(p, borders, Math.abs(beside[0] - p[0]));
}
