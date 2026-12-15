import type { MapState, Pin } from "@/bindings";
import { AreaJoins } from "@/features/map-view/chain-layer/area-joins";
import { LevelArrows } from "@/features/map-view/chain-layer/level-arrows";
import { usePanel } from "@/features/map-view/panel-store";
import type { Box, Level } from "@/lib/map/levels";

/** Props for {@link ChainLayer}. */
interface ChainLayerProps {
  state: MapState;
  level: Level;
  frame: Box;
  /** Where a pin stands before it's spread. */
  place: (p: Pin) => readonly [number, number];
  /** A pin's radius at the size setting's 1. */
  r: number;
  onLevel: (level: Level) => void;
}

/** The Dev map's chain over the level: arrows between its pins, or on the
 * world map between its areas. It subscribes to whether this is the bench's
 * map. */
export function ChainLayer({ level, ...on }: ChainLayerProps) {
  const bench = usePanel((s) => s.bench);

  if (!bench) return null;

  return level.area === null ? (
    <AreaJoins state={on.state} level={level} r={on.r} />
  ) : (
    <LevelArrows level={level} {...on} />
  );
}
