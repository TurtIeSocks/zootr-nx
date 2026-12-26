import type { Area } from "@/bindings";
import type { PanelState } from "@/features/map-view/panel-store";
import { areaOf, isDungeon } from "@/lib/map/levels";

/** The area panel `s` shows, a room plan's the one it opens from. */
export function shownArea({ state, level }: PanelState): Area | undefined {
  const shown = areaOf(state, level);
  return state.areas.find((a) => a.name === shown?.host) ?? shown;
}

/** `name` with the age panel `s` shows, where `area` has a map for each
 * age. */
export function aged({ level }: PanelState, area: Area, name: string) {
  const [child, adult] = area.maps;
  if (isDungeon(area) || child === adult) return name;
  return `${name} (${level.age === 0 ? "child" : "adult"})`;
}
