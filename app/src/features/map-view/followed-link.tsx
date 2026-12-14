import { memo, useEffect } from "react";
import type { Here, MapState } from "@/bindings";
import { LinkMark } from "@/features/map-view/link-mark";
import { usePanel } from "@/features/map-view/panel-store";
import { useMode } from "@/features/map-view/use-follow";
import { linkOn } from "@/lib/map/follow";
import { type Box, inside, type Level } from "@/lib/map/levels";

/** Where `level` draws Link's mark and which way it points, if at all. */
function markOf(state: MapState, level: Level, here: Here) {
  const at = linkOn(state, level, here);
  return at && { x: at[0], z: at[1], yaw: here.yaw ?? 0 };
}

/** Props for {@link FollowedLink}. */
interface FollowedLinkProps {
  state: MapState;
  level: Level;
  /** Half his arrow's length. */
  r: number;
  /** The level's picture, the most the map pans to keep him in. */
  whole: Box;
  setBox: React.Dispatch<React.SetStateAction<Box>>;
}

/** Link's mark where the game has him, while Follow's on (always, on the
 * minimap), and while following, the map panned to keep him in view. Only
 * this re-renders as he moves. */
export const FollowedLink = memo(function FollowedLink({
  state,
  level,
  r,
  whole,
  setBox,
}: FollowedLinkProps) {
  const start = usePanel((s) => s.mode);
  const bare = usePanel((s) => s.bare);
  const mode = useMode(start);
  const here = usePanel((s) => s.here);

  const link =
    (bare || mode !== "off") && here ? markOf(state, level, here) : null;
  const following = mode === "following";
  const { x: lx, z: lz } = link ?? {};

  useEffect(() => {
    // Off the picture there's nothing to see round him.
    if (!following || lx === undefined || lz === undefined) return;
    if (!inside(whole, lx, lz)) return;
    setBox((b) =>
      near(b, lx, lz) ? b : [lx - b[2] / 2, lz - b[3] / 2, b[2], b[3]],
    );
  }, [following, lx, lz, whole, setBox]);

  if (!link) return null;

  return <LinkMark x={link.x} z={link.z} yaw={link.yaw} r={r} />;
});

/** Whether `(x, z)` lies well inside `box`, a tenth of it from each edge. */
function near([left, top, w, d]: Box, x: number, z: number) {
  return inside([left + w / 10, top + d / 10, w * 0.8, d * 0.8], x, z);
}
