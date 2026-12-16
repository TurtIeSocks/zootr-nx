import type { MapState, Variant } from "@/bindings";
import {
  floorOf,
  pickVariant,
  stateKey,
  waterKey,
} from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** The way the dungeon floor `level` shows is drawn, as its pickers
 * chose; none off a dungeon floor. */
export function useVariant(state: MapState, level: Level): Variant | undefined {
  const at = floorOf(state, level);
  const waterAt = at ? waterKey(state, at.dungeon) : "";

  const water = useShell((s) => s.pages?.mapVariants?.water?.[waterAt]);

  const stateAt = at ? stateKey(state, at.dungeon, at.floor.label) : "";

  const chosen = useShell((s) => s.pages?.mapVariants?.state?.[stateAt]);

  return at ? pickVariant(at.floor.variants, water, chosen) : undefined;
}
