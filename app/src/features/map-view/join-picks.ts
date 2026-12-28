import type { StoreApi } from "zustand";
import { commands, type DevJoins, type DevRoom } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import { GAP } from "@/features/map-view/paint-tool";
import type { PanelState } from "@/features/map-view/panel-store";
import { nameOf } from "@/features/map-view/part-title";
import { openPart, type RoomAt, roomKey } from "@/features/map-view/rooms-data";
import { said } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { useShell } from "@/stores/shell";

/** The zones shift-clicked on the map to join into one (auto paint spec, 3),
 * in the shell store. */

/** Whether a tool that takes the map's clicks is out. */
export function toolOut() {
  const { pen, outline, paint, ruler, mapPick, split } =
    useShell.getState().pages ?? {};
  return !!(pen || outline || paint || ruler || mapPick || split);
}

/** Picks zone `at`, or drops it if it's picked. One of another map starts
 * over. */
export function pickJoin(at: RoomAt) {
  const joins = useShell.getState().pages?.joins;
  const had = joins?.map === at.map ? joins : { map: at.map, zones: [] };
  const key = roomKey(at);
  const zones = had.zones.includes(key)
    ? had.zones.filter((z) => z !== key)
    : [...had.zones, key];
  useShell.setPath(
    "pages.joins",
    zones.length > 0 ? { ...had, zones } : undefined,
  );
}

/** Drops them all. */
export function dropJoins() {
  if (useShell.getState().pages?.joins)
    useShell.setPath("pages.joins", undefined);
}

/** `rooms`' zones picked by `keys` on `map`, in the order picked. */
export const joining = (rooms: DevRoom[], map: string, keys: string[]) =>
  keys.flatMap(
    (key) => rooms.find((r) => roomKey({ map, ...r }) === key) ?? [],
  );

/** `zones` of `map` as the backend takes them. */
export const pickedOf = (map: string, zones: DevRoom[]) => ({
  map,
  zones: zones.map(({ leaf, part }): [string, string] => [leaf, part]),
});

/** What joining would do, by the zones as JSON and the logic's version. */
export const loadJoin = (key: string): Promise<DevJoins> =>
  atWork("Reading the zones picked", () =>
    call(commands.devJoins(JSON.parse(key.slice(0, key.lastIndexOf("@"))))),
  );

/** What goes with a join, none for no link. */
export function dropsSaid({ links, asks }: DevJoins) {
  if (links === 0) return null;
  const between = `${count(links, "link")} between them`;
  if (asks.length === 0) return between;
  const who = asks.length === links ? "which" : asks.length;
  const verb = asks.length === 1 ? "asks" : "ask";
  return `${between}, ${who} ${verb} for ${[...new Set(asks)].join(", ")}`;
}

/** Joins `zones` of `map` into `keep`, one of them, saved at once, and opens
 * its card. */
export async function joinZones(
  panel: StoreApi<PanelState>,
  map: string,
  zones: DevRoom[],
  keep: DevRoom,
) {
  const sorted = await inTurn(
    () => call(commands.devJoin(pickedOf(map, zones), keep.part, GAP)),
    "Joining zones",
  );
  dropJoins();
  const done = `${count(zones.length, "zone")} joined into ${nameOf(keep)}`;
  offerUndo(panel, said(panel, done, sorted), sorted.version);
  openPart({ map, room: keep.room, part: keep.part });
  await settled(panel, sorted.version);
}
