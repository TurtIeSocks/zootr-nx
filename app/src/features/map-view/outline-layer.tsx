import { useEffect } from "react";
import type { Area } from "@/bindings";
import { clearOutline } from "@/features/map-view/outline-draft";
import { OutlineRing } from "@/features/map-view/outline-ring";
import { usePanel } from "@/features/map-view/panel-store";
import { roomsWhere } from "@/features/map-view/rooms";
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
 * until it's saved. A change of map drops it. */
export function OutlineLayer({ area, level, frame, r }: OutlineLayerProps) {
  const map = useShell((s) => s.pages?.outline?.map);
  const floor = useShell((s) => s.pages?.outline?.floor);
  const saved = useShell((s) => s.pages?.outline?.sorted);

  const dev = usePanel((s) => s.dev.on);

  const where = roomsWhere(area, level, frame);
  const shown = dev ? where?.map : undefined;

  useEffect(
    () => () => {
      if (shown && useShell.getState().pages?.outline?.map === shown)
        clearOutline();
    },
    [shown],
  );

  if (!where || !shown || map !== shown || floor !== where.floor || saved)
    return null;

  return <OutlineRing frame={frame} r={r} />;
}
