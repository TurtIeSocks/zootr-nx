import type { MapState, Variant } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { floorOf, variantOf } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** The way the dungeon floor `level` shows is drawn: the running game's,
 * while its dungeon follows the game, else as its pickers chose; none off
 * a dungeon floor. */
export function useVariant(state: MapState, level: Level): Variant | undefined {
  const kept = useShell((s) => s.pages?.mapVariants);

  const at = floorOf(state, level);
  const dungeon = at?.dungeon ?? "";
  const floor = at?.floor.label ?? "";

  const told = usePanel((s) => s.following?.[dungeon]?.[floor]);

  return at ? variantOf(state, dungeon, at.floor, told, kept) : undefined;
}
