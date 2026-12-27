import { memo, useEffect } from "react";
import type { Here, MapState } from "@/bindings";
import { LinkMark } from "@/features/map-view/link-mark";
import { usePanel } from "@/features/map-view/panel-store";
import { Placed } from "@/features/map-view/placed";
import { useMode } from "@/features/map-view/use-follow";
import { linkOn } from "@/lib/map/follow";
import type { Level, Point } from "@/lib/map/levels";

/** Where `level` draws Link's mark and which way it points, if at all. */
function markOf(state: MapState, level: Level, here: Here) {
  const at = linkOn(state, level, here);
  return at && { x: at[0], y: here.at[1] ?? 0, z: at[1], yaw: here.yaw ?? 0 };
}

/** Props for {@link FollowedLink}. */
interface FollowedLinkProps {
  state: MapState;
  level: Level;
  /** Half his arrow's length. */
  r: number;
  /** Keeps a point in view, moving the map over to it. */
  bring: (at: Point) => void;
}

/** Link's mark where the game has him, while Follow's on (always, on the
 * minimap), and while following, the map panned to keep him in view. Only
 * this re-renders as he moves. */
export const FollowedLink = memo(function FollowedLink({
  state,
  level,
  r,
  bring,
}: FollowedLinkProps) {
  const start = usePanel((s) => s.mode);
  const bare = usePanel((s) => s.bare);
  const mode = useMode(start);
  const here = usePanel((s) => s.here);

  const link =
    (bare || mode !== "off") && here ? markOf(state, level, here) : null;
  const following = mode === "following";
  const { x, y, z } = link ?? {};

  useEffect(() => {
    if (!following || x === undefined || y === undefined || z === undefined)
      return;
    bring([x, y, z]);
  }, [following, x, y, z, bring]);

  if (!link) return null;

  return (
    <Placed at={[link.x, link.y, link.z]}>
      <LinkMark yaw={link.yaw} r={r} />
    </Placed>
  );
});
