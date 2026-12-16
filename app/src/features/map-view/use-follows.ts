import type { MapState } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { floorOf, waterKey } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Whether the dungeon floor `level` shows follows the running game:
 * undefined where the game gives no way for it (no game, or a floor
 * drawn one way), false once picked by hand. */
export function useFollows(state: MapState, level: Level): boolean | undefined {
  const at = floorOf(state, level);
  const dungeon = at?.dungeon ?? "";
  const floor = at?.floor.label ?? "";

  const told = usePanel((s) => s.following?.[dungeon]?.[floor]);

  const manualAt = at ? waterKey(state, dungeon) : "";

  const manual = useShell((s) => s.pages?.mapVariants?.manual?.[manualAt]);

  return told === undefined ? undefined : !manual;
}
