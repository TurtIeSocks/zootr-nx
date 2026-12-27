import { useEffect } from "react";
import type { Area } from "@/bindings";
import { dropDrawn } from "@/features/map-view/outline-draft";
import { OutlineRing } from "@/features/map-view/outline-ring";
import { usePanel } from "@/features/map-view/panel-store";
import { roomsWhere } from "@/features/map-view/rooms";
import { useFloors } from "@/features/map-view/shown-levels";
import type { Box, Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Props for {@link OutlineLayer}. */
interface OutlineLayerProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** The zone outline being drawn (hand-owned places spec, C4), over every
 * other layer while dev mode is on and the map and floor shown are its,
 * until it's saved. A change of map drops it, and the floor zones picked. */
export function OutlineLayer({ area, level, frame, r }: OutlineLayerProps) {
  const map = useShell((s) => s.pages?.outline?.map);
  const floor = useShell((s) => s.pages?.outline?.floor);

  const dev = usePanel((s) => s.dev.on);

  const where = roomsWhere(area, level, frame);

  const floors = useFloors(where?.floor ?? null);

  const shown = dev ? where?.map : undefined;

  useEffect(
    () => () => {
      if (shown) dropDrawn(shown);
    },
    [shown],
  );

  if (!shown || map !== shown || !floors.includes(floor ?? null)) return null;

  return <OutlineRing frame={frame} r={r} />;
}
