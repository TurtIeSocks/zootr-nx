import type { SpotAt } from "@/features/map-view/use-spot";
import type { Corner, Rings } from "@/lib/map/rings";
import { snapRings, snapTo } from "@/lib/map/snap";

/** How near a border the pointer snaps to it, in pixels. */
const REACH = 10;

/** A pointer event over the map, and what finds the map under it. */
interface Aim {
  e: React.MouseEvent<SVGElement>;
  spot: SpotAt;
}

/** How near that is on the map at height `y` under the pointer, none with
 * Alt held. */
function reachOf({ e, spot }: Aim, y?: number) {
  if (e.altKey) return null;
  const at = spot(e.currentTarget, e.clientX, e.clientY, y);
  const beside = spot(e.currentTarget, e.clientX + REACH, e.clientY, y);
  return at && beside && Math.hypot(beside[0] - at[0], beside[1] - at[1]);
}

/** Where `p`, under the pointer, snaps to on `borders`, the other zones'
 * outlines. None far from them, or with Alt held. */
export function snapAt(aim: Aim, p: Corner, borders: Rings[]): Corner | null {
  const reach = reachOf(aim, p[2]);
  return reach ? snapTo(p, borders, reach) : null;
}

/** `rings`, dragged to where they are by the pointer at height `y`, snapped
 * to `borders` by whichever corner is nearest one, if any is near. */
export function snapAll(
  aim: Aim,
  rings: Rings,
  borders: Rings[],
  y?: number,
): Rings {
  const reach = reachOf(aim, y);
  return reach ? snapRings(rings, borders, reach) : rings;
}
