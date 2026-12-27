import type { Area } from "@/bindings";
import type { PanelState } from "@/features/map-view/panel-store";
import { areaOf } from "@/lib/map/levels";

/** The area panel `s` shows, a room plan's the one it opens from. */
export function shownArea({ state, level }: PanelState): Area | undefined {
  const shown = areaOf(state, level);
  return state.areas.find((a) => a.name === shown?.host) ?? shown;
}

/** The ages, by the index an area's maps have them at. */
const AGES = ["child", "adult"] as const;

/** Whether `area` has a map for each age. */
const twoMaps = ({ maps: [child, adult], ...area }: Area) =>
  !area.dungeon && child !== adult;

/** The age panel `s` shows, none where `area` has one map for both. */
export const ageOf = ({ level }: PanelState, area: Area) =>
  twoMaps(area) ? AGES[level.age] : null;

/** The map of the age panel `s` doesn't show, none where `area` has one
 * for both or none for that age. */
export function otherMap({ level }: PanelState, area: Area) {
  const age = level.age === 0 ? 1 : 0;
  const map = twoMaps(area) ? area.maps[age] : null;
  return map ? { map, age: AGES[age] } : null;
}

/** {@link otherMap} of the area panel `s` shows, by name. */
export function otherAgeMap(s: PanelState) {
  const area = shownArea(s);
  return (area && otherMap(s, area)?.map) ?? null;
}

/** `name` with the age panel `s` shows, where `area` has a map for each
 * age. */
export function aged(s: PanelState, area: Area, name: string) {
  const age = ageOf(s, area);
  return age ? `${name} (${age})` : name;
}
