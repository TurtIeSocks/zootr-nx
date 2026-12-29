import type { ComponentProps } from "react";
import { AreaBadges } from "@/features/map-view/area-badges";
import { DoorBadges } from "@/features/map-view/door-badges";
import { ExitMarks } from "@/features/map-view/exit-marks";
import { usePanel } from "@/features/map-view/panel-store";
import { isDungeon } from "@/lib/map/levels";

/** How much bigger the places are on the minimap: their counts and names
 * are too small to read there at the size the other maps draw them. The
 * world map's areas stand close, and at twice the size cover each other. */
const MINIMAP = { world: 1.4, area: 2 };

/** Props for {@link PlaceMarks}. */
interface PlaceMarksProps
  extends Omit<ComponentProps<typeof DoorBadges>, "area">,
    Pick<ComponentProps<typeof AreaBadges>, "hidden">,
    Pick<ComponentProps<typeof ExitMarks>, "area"> {}

/** The places a map leads to: the world map's areas, an area's doors and
 * grottos, and the ways out. It subscribes to whether it's the minimap,
 * which draws them bigger. */
export function PlaceMarks({ area, hidden, r, ...marks }: PlaceMarksProps) {
  const size = usePanel((s) => s.bare)
    ? r * MINIMAP[area ? "area" : "world"]
    : r;

  const { state, level, frame, onLevel } = marks;

  return (
    <>
      {!area && <AreaBadges {...marks} hidden={hidden} r={size} />}
      {area && !isDungeon(area) && (
        <DoorBadges {...marks} area={area} r={size} />
      )}
      <ExitMarks
        state={state}
        level={level}
        area={area}
        frame={frame}
        r={size}
        onLevel={onLevel}
      />
    </>
  );
}
