import { useMemo } from "react";
import type { MapState, Pin } from "@/bindings";
import { ArrowLine } from "@/features/map-view/chain-layer/arrow-line";
import { EdgeBadge } from "@/features/map-view/chain-layer/edge-badge";
import { useArrows } from "@/features/map-view/chain-layer/use-arrows";
import { Placed } from "@/features/map-view/placed";
import { useLevels } from "@/features/map-view/shown-levels";
import { placeIn, useSpread } from "@/features/map-view/use-spread";
import { useMetres } from "@/features/map-view/view-3d";
import { edgePoint, groupEdges, levelLabel, reachOn } from "@/lib/map/chain";
import type { Box, Level, Point } from "@/lib/map/levels";
import { middle } from "@/lib/map/lines";

/** Props for {@link LevelArrows}. */
interface LevelArrowsProps {
  state: MapState;
  level: Level;
  frame: Box;
  /** A pin's radius at the size setting's 1. */
  r: number;
  onLevel: (level: Level) => void;
}

/** The chain's arrows over an area's or a dungeon floor's pins. One that
 * goes on in another map ends at this one's edge, at a badge naming where:
 * clicking it goes there, the chain kept. */
export function LevelArrows({
  state,
  level,
  frame,
  r,
  onLevel,
}: LevelArrowsProps) {
  const arrows = useArrows();
  const spread = useSpread();
  const metres = useMetres(r);
  const levels = useLevels(level);

  const at = (p: Pin) => placeIn(spread, p.hash, p);

  // Kept, because the map draws on every pan and zoom, and this is work over
  // every arrow.
  const drawn = useMemo(
    () => reachOn(state, level, arrows, levels).drawn,
    [state, level, arrows, levels],
  );
  const edges = useMemo(
    () => reachOn(state, level, arrows, levels).edges,
    [state, level, arrows, levels],
  );

  return (
    <>
      {drawn.map((d) => (
        <ArrowLine
          key={`${d.from.hash}>${d.to.hash}>${d.glow}`}
          from={at(d.from)}
          to={at(d.to)}
          glow={d.glow}
          r={r}
        />
      ))}
      {groupEdges(edges).map((group) => {
        const [mx, my, mz] = middle(group.edges.map((e) => at(e.pin)));
        const [bx, bz] = edgePoint(frame, [mx, mz], metres * 2);
        const badge: Point = [bx, my, bz];
        return (
          <g key={`${group.at.area}-${group.at.age}-${group.at.floor}`}>
            {group.edges.map((e) => (
              <ArrowLine
                key={`${e.pin.hash}>${e.out}>${e.glow}`}
                from={e.out ? at(e.pin) : badge}
                to={e.out ? badge : at(e.pin)}
                glow={e.glow}
                r={r}
              />
            ))}
            <Placed at={badge}>
              <EdgeBadge
                r={r}
                label={levelLabel(state, group.at)}
                onOpen={() => onLevel(group.at)}
              />
            </Placed>
          </g>
        );
      })}
    </>
  );
}
