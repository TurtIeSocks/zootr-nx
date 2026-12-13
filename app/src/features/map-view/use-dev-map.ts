import { useMemo } from "react";
import {
  commands,
  type MapPart,
  type MapShortcut,
  type MapState,
  type PlandoPins,
} from "@/bindings";
import { useDevLogic } from "@/features/map-view/dev-logic";
import { type DevView, devMap } from "@/features/map-view/dev-view";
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
  version === null ? Promise.resolve(null) : call(commands.devMapParts());

/** Every shortcut, under its area, asked for only once dev mode is on. */
const loadShortcuts = (on: boolean): Promise<MapShortcut[] | null> =>
  on ? call(commands.devShortcuts()) : Promise.resolve(null);

/** The map, rows and doors to draw: the seed's, or in dev mode every
 * pinnable check's, the seed's doors seen through, with the logic their
 * pins and cards show. Until every check is in, or if it can't be read,
 * dev mode draws the seed's and says why, as it does a warp that failed
 * or logic it couldn't read. */
export function useDevMap(state: MapState) {
  const on = useMapDev();
  const rows = useChecks((s) => s.rows);
  const doors = useChecks((s) => s.doors);
  const every = useLoad(loadPins, on, true);
  const pins = on && every.status === "ok" ? every.data : null;
  const failed = on && every.status === "error" ? every.error : undefined;
  const warping = useRequestState();
  const { logic, failed: unread, reload } = useDevLogic(on);
  const read = useLoad(loadParts, on ? (logic?.version ?? 0) : null, true);
  const parts =
    on && read.status === "ok" ? (read.data ?? undefined) : undefined;
  const unparted = on && read.status === "error" ? read.error : undefined;
  const quick = useLoad(loadShortcuts, on, true);
  const shortcuts =
    on && quick.status === "ok" ? (quick.data ?? undefined) : undefined;
  const drawn = useMemo(() => {
    const pinned = (s: MapState) => new Set(s.pins.map((p) => p.hash));
    const more = { warping, logic, reload, parts, shortcuts };
    if (!pins) {
      const view: DevView = { on, undealt: new Set(), pinned: pinned(state) };
      return { state, all: rows, doors, view: { ...view, ...more } };
    }
    const dev = devMap(state, rows, doors, pins);
    const view = { on, undealt: dev.undealt, pinned: pinned(dev.state) };
    return {
      state: dev.state,
      all: dev.rows,
      doors: dev.doors,
      view: { ...view, ...more },
    };
  }, [on, pins, state, rows, doors, warping, logic, reload, parts, shortcuts]);
  return { ...drawn, error: failed ?? unread ?? unparted };
}
