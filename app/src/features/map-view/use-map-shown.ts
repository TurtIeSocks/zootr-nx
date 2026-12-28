import { useMemo } from "react";
import type { MapShown, MapState } from "@/bindings";
import { useAfter } from "@/features/map-view/use-after";
import { useWays } from "@/features/map-view/use-ways";
import type { Level } from "@/lib/map/levels";

/** The state the 3D map shows `level`'s area in: each of a dungeon's floors
 * in its own. Kept while it says the same: a new one opens the ground's view
 * again, and every zone on it blinks. */
export function useMapShown(state: MapState, level: Level): MapShown {
  const drawn = useWays(state, level);
  const after = useAfter(state, level);

  const { age, floor } = level;

  const states = Object.fromEntries(
    drawn.flatMap((f) => (f.state === null ? [] : [[f.label, f.state]])),
  );
  const shown = JSON.stringify({
    child: age === 0,
    water: drawn.find((f) => f.water !== null)?.water ?? null,
    states,
    at: floor !== null && floor in states ? floor : null,
    after,
    refilled: state.refilled,
  } satisfies MapShown);

  return useMemo(() => JSON.parse(shown) as MapShown, [shown]);
}
