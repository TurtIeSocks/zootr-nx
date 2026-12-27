import { memo, useEffect } from "react";
import type { Here, Looking, MapState } from "@/bindings";
import { LinkMark } from "@/features/map-view/link-mark";
import { usePanel } from "@/features/map-view/panel-store";
import { Placed } from "@/features/map-view/placed";
import { useMode } from "@/features/map-view/use-follow";
import { linkOn } from "@/lib/map/follow";
import type { Level, Point } from "@/lib/map/levels";

/** Where `level` draws Link's mark and which way it points, if at all.
 * `looking` has him since `here` did. */
function markOf(
  state: MapState,
  level: Level,
  here: Here,
  looking: Looking | null,
) {
  const now = looking ? { ...here, at: looking.at, yaw: looking.faces } : here;
  const at = linkOn(state, level, now);
  return at && { x: at[0], y: now.at[1] ?? 0, z: at[1], yaw: now.yaw ?? 0 };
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
  const looking = usePanel((s) => s.looking);

  const link =
    (bare || mode !== "off") && here
      ? markOf(state, level, here, looking)
      : null;
  // The game's camera keeps him in the middle itself.
  const following = mode === "following" && !looking;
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
