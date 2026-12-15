import { useMemo } from "react";
import type { MapState, Pin } from "@/bindings";
import { ArrowLine } from "@/features/map-view/chain-layer/arrow-line";
import { EdgeBadge } from "@/features/map-view/chain-layer/edge-badge";
import { useArrows } from "@/features/map-view/chain-layer/use-arrows";
import { useSpread } from "@/features/map-view/use-spread";
import { edgePoint, groupEdges, levelLabel, reachOn } from "@/lib/map/chain";
import type { Box, Level } from "@/lib/map/levels";

/** Props for {@link LevelArrows}. */
interface LevelArrowsProps {
  state: MapState;
  level: Level;
  frame: Box;
  /** Where a pin stands before it's spread. */
  place: (p: Pin) => readonly [number, number];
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
  place,
  r,
  onLevel,
}: LevelArrowsProps) {
  const arrows = useArrows();
  const spread = useSpread();

  const at = (p: Pin) => spread.get(p.hash) ?? place(p);

  // Kept, because the map draws on every pan and zoom, and this is work over
  // every arrow.
  const drawn = useMemo(
    () => reachOn(state, level, arrows).drawn,
    [state, level, arrows],
  );
  const edges = useMemo(
    () => reachOn(state, level, arrows).edges,
    [state, level, arrows],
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
        const [mx, mz] = group.edges
          .map((e) => at(e.pin))
          .reduce(([x, z], [px, pz]) => [x + px, z + pz], [0, 0]);
        const n = group.edges.length;
        const badge = edgePoint(frame, [mx / n, mz / n], r * 2);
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
            <EdgeBadge
              x={badge[0]}
              z={badge[1]}
              r={r}
              label={levelLabel(state, group.at)}
              onOpen={() => onLevel(group.at)}
            />
          </g>
        );
      })}
    </>
  );
}
