import { useMemo } from "react";
import {
  commands,
  type MapPart,
  type MapShortcut,
  type MapState,
  type PlandoPins,
} from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { useDevLogic } from "@/features/map-view/dev-logic";
import { drawMap, withError } from "@/features/map-view/dev-view";
import { useStepped } from "@/features/map-view/use-stepped";
import { call } from "@/lib/api";
import { useMapDev } from "@/lib/map/dev-mode";
import { useRequestState } from "@/lib/request";
import { useLoad } from "@/lib/use-load";
import { useChecks } from "@/stores/checks";

/** Every pinnable check, asked for only once dev mode is on. */
const loadPins = (on: boolean): Promise<PlandoPins | null> =>
  on ? call(commands.plandoPins()) : Promise.resolve(null);

/** Every part of the map a warp lands in, asked for in dev mode and again
 * for each version of its logic (`null` while off). */
const loadParts = (version: number | null): Promise<MapPart[] | null> =>
  version === null
    ? Promise.resolve(null)
    : atWork("Reading the zones", () => call(commands.devMapParts()));

/** Every shortcut, under its area, asked for only once dev mode is on. */
const loadShortcuts = (on: boolean): Promise<MapShortcut[] | null> =>
  on ? call(commands.devShortcuts()) : Promise.resolve(null);

/** The map, rows and doors to draw: the seed's (the bench's at its step
 * on the Dev map), or in dev mode every
 * pinnable check's, the seed's doors seen through, with the logic their
 * pins and cards show. Until every check is in, or if it can't be read,
 * dev mode draws the seed's and says why, as it does a warp that failed
 * or logic it couldn't read. */
export function useDevMap(state: MapState) {
  const doors = useChecks((s) => s.doors);

  const rows = useStepped();

  const on = useMapDev();

  const every = useLoad(loadPins, on, true);
  const warping = useRequestState();
  const { logic, failed: unread, reload } = useDevLogic(on);
  const read = useLoad(loadParts, on ? (logic?.version ?? 0) : null, true);
  const quick = useLoad(loadShortcuts, on, true);

  const pins = on && every.status === "ok" ? every.data : null;
  const failed = on && every.status === "error" ? every.error : undefined;

  const parts =
    on && read.status === "ok" ? (read.data ?? undefined) : undefined;
  const unparted = on && read.status === "error" ? read.error : undefined;

  const shortcuts =
    on && quick.status === "ok" ? (quick.data ?? undefined) : undefined;
  const error = failed ?? unread ?? unparted;

  const drawn = useMemo(
    () =>
      drawMap(on, state, rows, doors, pins, {
        warping,
        logic,
        reload,
        parts,
        shortcuts,
      }),
    [on, pins, state, rows, doors, warping, logic, reload, parts, shortcuts],
  );

  return useMemo(() => withError(drawn, error), [drawn, error]);
}
