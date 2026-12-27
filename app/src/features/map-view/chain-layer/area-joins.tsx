import { useMemo } from "react";
import type { Area, MapState } from "@/bindings";
import { ArrowLine } from "@/features/map-view/chain-layer/arrow-line";
import { useArrows } from "@/features/map-view/chain-layer/use-arrows";
import { joinAreas } from "@/lib/map/chain";
import type { Point } from "@/lib/map/levels";
import { type Level, WORLD_SIZE } from "@/lib/map/levels";

/** Props for {@link AreaJoins}. */
interface AreaJoinsProps {
  state: MapState;
  level: Level;
  /** A pin's radius, which an area badge's is a multiple of. */
  r: number;
}

/** An area's badge on the world map. */
const badgeAt = (a: Area): Point => [
  (a.world?.[0] ?? 0) * WORLD_SIZE[0],
  0,
  (a.world?.[1] ?? 0) * WORLD_SIZE[1],
];

/** The chain's arrows on the world map, from one area's badge to the
 * next's. */
export function AreaJoins({ state, level, r }: AreaJoinsProps) {
  const arrows = useArrows();

  // Kept, because the map draws on every pan and zoom.
  const joins = useMemo(
    () => joinAreas(state, level, arrows),
    [state, level, arrows],
  );

  return joins.map((j) => (
    <ArrowLine
      key={`${j.from.name}>${j.to.name}>${j.glow}`}
      from={badgeAt(j.from)}
      to={badgeAt(j.to)}
      glow={j.glow}
      r={r * 1.6}
    />
  ));
}
