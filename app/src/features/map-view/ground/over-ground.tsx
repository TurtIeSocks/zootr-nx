import { useEffect, useState } from "react";
import { MapEdits } from "@/features/map-view/map-edits";
import { MapMarks } from "@/features/map-view/map-marks";
import { MapPickLayer } from "@/features/map-view/map-pick-layer";
import type { MapSvgProps } from "@/features/map-view/map-svg";
import { RulerLayer } from "@/features/map-view/ruler-layer";
import { View3dContext } from "@/features/map-view/view-3d";
import type { Box } from "@/lib/map/levels";
import type { Stage } from "./stage";
import { type OpenView, openView } from "./view";

/** A pin's radius at the size setting's 1, in pixels. */
const PIN = 7;

/** Props for {@link OverGround}. */
interface OverGroundProps extends Omit<MapSvgProps, "area" | "frame"> {
  stage: Stage;
  area: NonNullable<MapSvgProps["area"]>;
  frame: Box;
}

/** The map's marks over its ground in 3D (map in 3D spec, 3): the flat
 * map's own, each at its real height and as large however far off. */
export function OverGround({ stage, area, frame, ...props }: OverGroundProps) {
  const [view, setView] = useState<OpenView | null>(null);

  const child = props.level.age === 0;
  const where = { area, level: props.level, frame, r: PIN };

  useEffect(() => {
    const opened = openView(stage, area.name, child, frame);
    setView(opened);
    return () => {
      opened.close();
      setView(null);
    };
  }, [stage, area.name, child, frame]);

  return (
    <svg
      role="presentation"
      className="pointer-events-none absolute inset-0 size-full overflow-hidden"
    >
      {view && (
        <View3dContext value={view}>
          <g className="pointer-events-auto">
            <MapMarks
              {...props}
              area={area}
              frame={frame}
              r={PIN}
              bring={view.bring}
            />
            <MapEdits {...where} />
            <RulerLayer {...where} />
            <MapPickLayer {...where} />
          </g>
        </View3dContext>
      )}
    </svg>
  );
}
