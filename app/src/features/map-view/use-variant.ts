import type { MapState, Variant } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import {
  floorOf,
  pickVariant,
  stateKey,
  waterKey,
} from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** The way the dungeon floor `level` shows is drawn: the running game's,
 * while its dungeon follows the game, else as its pickers chose; none off
 * a dungeon floor. */
export function useVariant(state: MapState, level: Level): Variant | undefined {
  const at = floorOf(state, level);
  const dungeon = at?.dungeon ?? "";
  const floor = at?.floor.label ?? "";

  const liveWater = usePanel((s) => s.following?.[dungeon]?.[floor]?.water);
  const liveState = usePanel((s) => s.following?.[dungeon]?.[floor]?.state);

  const waterAt = at ? waterKey(state, dungeon) : "";

  const manual = useShell((s) => s.pages?.mapVariants?.manual?.[waterAt]);
  const water = useShell((s) => s.pages?.mapVariants?.water?.[waterAt]);

  const stateAt = at ? stateKey(state, dungeon, floor) : "";

  const chosen = useShell((s) => s.pages?.mapVariants?.state?.[stateAt]);

  // A followed floor has at least one axis, so the game's answer holds it.
  const follows = !manual && liveWater !== undefined;

  if (!at) return undefined;

  return follows
    ? pickVariant(
        at.floor.variants,
        liveWater ?? undefined,
        liveState ?? undefined,
      )
    : pickVariant(at.floor.variants, water, chosen);
}
