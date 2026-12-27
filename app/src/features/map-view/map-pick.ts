import { closeRuler } from "@/features/map-view/ruler-tool";
import type { MapPick } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** A card's ask for a click on the map (draw the logic spec, 6 and 7): a
 * switch for a rule, or where a new link goes, on any floor. In the shell
 * store. */

/** Asks for one. What else takes the map's clicks is put away. */
export function askMap(pick: MapPick) {
  closeRuler();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    outline: undefined,
    picks: undefined,
    pen: undefined,
    paint: undefined,
    mapPick: pick,
  }));
}

/** Stops asking, or only what `by` asks. */
export function dropMapPick(by?: string) {
  const asked = useShell.getState().pages?.mapPick;
  if (asked && (by === undefined || asked.by === by))
    useShell.setPath("pages.mapPick", undefined);
}
