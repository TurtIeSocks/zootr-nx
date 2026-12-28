import { useEffect, useMemo, useState } from "react";
import type { GroundFloor, MapShown } from "@/bindings";
import { MapEdits } from "@/features/map-view/map-edits";
import { MapMarks } from "@/features/map-view/map-marks";
import { MapPickLayer } from "@/features/map-view/map-pick-layer";
import type { MapSvgProps } from "@/features/map-view/map-svg";
import { RulerLayer } from "@/features/map-view/ruler-layer";
import { ShownLevels, useAllFloors } from "@/features/map-view/shown-levels";
import { View3dContext } from "@/features/map-view/view-3d";
import { type Box, stacked } from "@/lib/map/levels";
import { PaintLayer } from "./paint-layer";
import { SplitLayer } from "./split-layer";
import type { Stage } from "./stage";
import { type OpenView, openView } from "./view";

/** A pin's radius at the size setting's 1, in pixels. */
const PIN = 7;

/** Props for {@link OverGround}. */
interface OverGroundProps extends Omit<MapSvgProps, "area" | "frame"> {
  stage: Stage;
  area: NonNullable<MapSvgProps["area"]>;
  frame: Box;
  /** The state it's in. */
  shown: MapShown;
  /** Its floors, in a dungeon. */
  floors: GroundFloor[];
}

/** The map's marks over its ground in 3D (map in 3D spec, 3): the flat
 * map's own, each at its real height and as large however far off. In a
 * dungeon each floor shown has its own. */
export function OverGround({
  stage,
  area,
  frame,
  shown,
  floors,
  ...props
}: OverGroundProps) {
  const [view, setView] = useState<OpenView | null>(null);

  useEffect(() => {
    const opened = openView(stage, area.name, shown, frame, floors);
    setView(opened);
    return () => {
      opened.close();
      setView(null);
    };
  }, [stage, area.name, shown, frame, floors]);

  return (
    <svg
      role="presentation"
      className="pointer-events-none absolute inset-0 size-full overflow-hidden"
    >
      {view && (
        <View3dContext value={view}>
          <g className="pointer-events-auto">
            <Marks {...props} area={area} frame={frame} bring={view.bring} />
            <PaintLayer
              stage={stage}
              area={area}
              level={props.level}
              frame={frame}
              shown={shown}
            />
          </g>
        </View3dContext>
      )}
    </svg>
  );
}

/** Props for {@link Marks}. */
interface MarksProps
  extends Omit<OverGroundProps, "stage" | "shown" | "floors"> {
  bring: OpenView["bring"];
}

/** Everything over the ground, by the floors shown. */
function Marks(props: MarksProps) {
  const all = useAllFloors();

  const { state, level, area, frame } = props;
  const where = { area, level, frame, r: PIN };

  // Kept: every mark compares its level.
  const levels = useMemo(() => stacked(state, level, all), [state, level, all]);

  return (
    <ShownLevels value={levels}>
      {levels.map((level) => (
        <MapMarks key={level.floor} {...props} level={level} r={PIN} />
      ))}
      <MapEdits {...where} />
      <SplitLayer {...where} />
      <RulerLayer {...where} />
      <MapPickLayer {...where} />
    </ShownLevels>
  );
}
