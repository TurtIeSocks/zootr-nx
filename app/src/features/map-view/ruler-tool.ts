import type { Area } from "@/bindings";
import { isDungeon, isRoom, type Level } from "@/lib/map/levels";
import { putAway, type Sheet } from "@/stores/measure";
import type { PagesMoments } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The ruler (measuring tools spec, part 3): while it's out, two clicks on
 * the map measure between them. */

/** What takes the map's clicks but the ruler, put away. */
export const NO_TOOL = {
  outline: undefined,
  joins: undefined,
  pen: undefined,
  mapPick: undefined,
  paint: undefined,
  split: undefined,
  linkDrafts: undefined,
} as const satisfies PagesMoments;

/** Takes the ruler out. The Draw button's pen, an outline being drawn
 * and a card's ask take the map's clicks too, so they go. */
export const openRuler = () =>
  useShell.setPath("pages", (pages) => ({
    ...pages,
    ...NO_TOOL,
    ruler: true,
  }));

/** Puts the ruler away, with what it measured. */
export function closeRuler() {
  if (!useShell.getState().pages?.ruler) return;
  useShell.setPath("pages.ruler", undefined);
  putAway();
}

/** What a map shows on `level`, none on the world map, which has no one
 * scale, or an age with no map. */
export function sheetOf(area: Area | undefined, level: Level): Sheet | null {
  const map = area?.maps[level.age];
  if (!area || !map) return null;
  return {
    map,
    floor: isDungeon(area) ? level.floor : null,
    room: isRoom(area) ? area.name : null,
    child: level.age === 0,
  };
}

/** Whether `sheet` shows the place `end` is, with `floors` shown at once. An
 * area's map has no floors, whatever the place says. */
export const holds = (
  sheet: Sheet,
  end: Omit<Sheet, "child">,
  floors: (string | null)[],
) =>
  end.map === sheet.map &&
  end.room === sheet.room &&
  (sheet.floor === null || floors.includes(end.floor));
