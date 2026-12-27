import { useMemo } from "react";
import type { MapState, Variant } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { dungeonOf, variantOf } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** The way a dungeon's floor is drawn. */
interface Way extends Variant {
  label: string;
}

/** The way each floor of the dungeon `level` is in is drawn, the lowest
 * first, as {@link useVariant} has it: none out of one. Kept: the 3D map asks
 * for its ground again when it changes. */
export function useWays(state: MapState, level: Level): Way[] {
  const kept = useShell((s) => s.pages?.mapVariants);

  const dungeon = dungeonOf(state, level) ?? "";

  const told = usePanel((s) => s.following?.[dungeon]);

  return useMemo(
    () =>
      (state.floors[dungeon] ?? []).flatMap((floor) => {
        const { label } = floor;
        const as = variantOf(state, dungeon, floor, told?.[label], kept);
        return as ? [{ label, ...as }] : [];
      }),
    [state, dungeon, told, kept],
  );
}
