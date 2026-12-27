import { useMemo } from "react";
import type { MapShown, MapState } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { useAfter } from "@/features/map-view/use-after";
import { dungeonOf, variantOf } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** The state the 3D map shows `level`'s area in: each of a dungeon's floors
 * in its own, as {@link useVariant} has it. Kept: the ground is asked for
 * again when it changes. */
export function useMapShown(state: MapState, level: Level): MapShown {
  const kept = useShell((s) => s.pages?.mapVariants);

  const after = useAfter(state, level);

  const { age, floor } = level;
  const dungeon = dungeonOf(state, level) ?? "";

  const told = usePanel((s) => s.following?.[dungeon]);

  return useMemo(() => {
    const drawn = (state.floors[dungeon] ?? []).flatMap((floor) => {
      const { label } = floor;
      const as = variantOf(state, dungeon, floor, told?.[label], kept);
      return as ? [{ label, ...as }] : [];
    });
    const states = Object.fromEntries(
      drawn.flatMap((f) => (f.state === null ? [] : [[f.label, f.state]])),
    );
    return {
      child: age === 0,
      water: drawn.find((f) => f.water !== null)?.water ?? null,
      states,
      at: floor !== null && floor in states ? floor : null,
      after,
      refilled: state.refilled,
    };
  }, [state, dungeon, age, floor, told, kept, after]);
}
