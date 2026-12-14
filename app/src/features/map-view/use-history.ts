import { useCallback, useEffect, useRef } from "react";
import type { MapState } from "@/bindings";
import { areaOf, atAge, known, type Level, WORLD } from "@/lib/map/levels";
import type { MapPlace } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The most levels a map's history holds: past that, the oldest goes. */
const DEPTH = 50;

/** Whether `a` and `b` are the same pane: an age alone doesn't make
 * another. */
const samePane = (a: Level, b: Level) =>
  a.area === b.area && a.floor === b.floor;

/** The path of `place`'s history in the shell store. */
const pathOf = (place: MapPlace) => `pages.mapView.${place}.back` as const;

/** The level back goes to: the history's last, or the world map with
 * none. */
const backTo = (history: Level[] | undefined) => history?.at(-1) ?? WORLD;

/** What back on `place`'s map goes to: an area, with a dungeon's floor,
 * or the world map. */
export function useBackName(place: MapPlace, state: MapState) {
  const history = useShell((s) => s.pages?.mapView?.[place]?.back);

  const to = backTo(history);
  const area = areaOf(state, to);

  if (!area) return "the world map";

  return to.floor ? `${area.label} ${to.floor}` : area.label;
}

/** A map's history of panes: each change of area or floor, whatever made
 * it (a pick, the search, follow moving with Link), keeps the pane it
 * left. Back goes to the last kept, at the age shown now, and off the
 * world map with none kept, to the world. Undefined on the world map with
 * nothing kept. The history goes with the map. */
export function useHistory(
  place: MapPlace,
  state: MapState,
  level: Level,
  onLevel: (level: Level) => void,
) {
  const depth = useShell((s) => s.pages?.mapView?.[place]?.back?.length ?? 0);

  /** The level last shown, and the one back is going to, which isn't
   * kept. */
  const shown = useRef(level);
  const going = useRef<Level | null>(null);

  const back = useCallback(() => {
    const history = useShell.getPath(pathOf(place)) ?? [];
    const to = atAge(state, known(state, backTo(history)), level.age);
    useShell.setPath(pathOf(place), history.slice(0, -1));
    going.current = to;
    onLevel(to);
  }, [place, state, level.age, onLevel]);

  useEffect(() => {
    const was = shown.current;
    shown.current = level;
    const returning = going.current;
    going.current = null;
    if (samePane(was, level) || (returning && samePane(returning, level)))
      return;
    useShell.setPath(pathOf(place), (h = []) => [...h, was].slice(-DEPTH));
  }, [place, level]);

  // The history goes with the map.
  useEffect(() => () => useShell.setPath(pathOf(place), undefined), [place]);

  return depth > 0 || level.area !== null ? back : undefined;
}
