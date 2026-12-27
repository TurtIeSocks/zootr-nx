import { memo } from "react";
import type { Area, MapState } from "@/bindings";
import { ExitMark } from "@/features/map-view/exit-mark";
import { Placed } from "@/features/map-view/placed";
import {
  type Box,
  exitsOn,
  type Level,
  levelFor,
  xyz,
  xz,
} from "@/lib/map/levels";

/** Props for {@link ExitMarks}. */
interface ExitMarksProps {
  state: MapState;
  level: Level;
  /** The area shown, none on the world map. */
  area: Area | undefined;
  /** The level's picture. */
  frame: Box;
  r: number;
  onLevel: (level: Level) => void;
}

/** An arrow out to each neighbouring area, on the side of the picture it
 * lies toward. */
export const ExitMarks = memo(function ExitMarks({
  state,
  level,
  area,
  frame,
  r,
  onLevel,
}: ExitMarksProps) {
  return exitsOn(state, level).map(({ link, to }) => {
    const [x, z] = xz(link);
    // Out is away from the picture's middle.
    const out = Math.atan2(
      z - (frame[1] + frame[3] / 2),
      x - (frame[0] + frame[2] / 2),
    );
    return (
      <Placed key={`${link.to}-${x}-${z}`} at={xyz(link)}>
        <ExitMark
          r={r * 0.9}
          out={out}
          label={to.label}
          onOpen={() => onLevel(levelFor(state, to, level.age, area))}
        />
      </Placed>
    );
  });
});
