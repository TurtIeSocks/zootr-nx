import { useMemo } from "react";
import { commands, type MapState, type PlandoPins } from "@/bindings";
import { call } from "@/lib/api";
import { useLoad } from "@/lib/use-load";
import { useMapDev } from "@/map/dev-mode";
import { type DevView, devMap } from "@/map/dev-view";
import { useChecks } from "@/stores/checks";

/** Every pinnable check, asked for only once dev mode is on. */
const loadPins = (on: boolean): Promise<PlandoPins | null> =>
  on ? call(commands.plandoPins()) : Promise.resolve(null);

/** The map, rows and doors to draw: the seed's, or in dev mode every
 * pinnable check's, the seed's doors seen through. Until every check is
 * in, or if it can't be read, dev mode draws the seed's and says why. */
export function useDevMap(state: MapState) {
  const on = useMapDev();
  const [rows] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const every = useLoad(loadPins, on, true);
  const pins = on && every.status === "ok" ? every.data : null;
  const error = on && every.status === "error" ? every.error : undefined;
  const drawn = useMemo(() => {
    if (!pins) {
      const view: DevView = { on, undealt: new Set() };
      return { state, all: rows, doors, view };
    }
    const dev = devMap(state, rows, doors, pins);
    const view: DevView = { on, undealt: dev.undealt };
    return { state: dev.state, all: dev.rows, doors: dev.doors, view };
  }, [on, pins, state, rows, doors]);
  return { ...drawn, error };
}
