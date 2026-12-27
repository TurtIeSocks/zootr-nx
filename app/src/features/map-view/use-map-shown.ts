import { useMemo } from "react";
import type { MapShown, MapState } from "@/bindings";
import { useAfter } from "@/features/map-view/use-after";
import { useWays } from "@/features/map-view/use-ways";
import type { Level } from "@/lib/map/levels";

/** The state the 3D map shows `level`'s area in: each of a dungeon's floors
 * in its own. Kept: the ground is asked for again when it changes. */
export function useMapShown(state: MapState, level: Level): MapShown {
  const drawn = useWays(state, level);
  const after = useAfter(state, level);

  const { age, floor } = level;

  return useMemo(() => {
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
  }, [state, drawn, age, floor, after]);
}
