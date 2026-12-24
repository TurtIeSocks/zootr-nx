import { commands, type DevRoom, type FloorZone } from "@/bindings";
import { startOutline } from "@/features/map-view/outline-draft";
import type { PanelState } from "@/features/map-view/panel-store";
import { openPart, roomOf, roomsNow } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { ringsOf } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import type { ZonePicks } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The game's floor zones picked on the map, to make a zone of (draw the
 * logic spec, 3), in the shell store. */

const put = (next: ZonePicks | undefined) =>
  useShell.setPath("pages.picks", next);

/** Drops the floor zones picked. */
export const dropPicks = () => put(undefined);

/** Where floor zone `id` of `map` lies, for its pick. */
export interface PickAt extends Pick<FloorZone, "room" | "floor"> {
  map: string;
  id: number;
}

/** Picks a floor zone, or drops one picked, and opens its room's card,
 * which makes a zone of them. One that can't join those picked is refused,
 * with why. */
export async function pickZone(panel: PanelState, at: PickAt) {
  const { outline, picks } = useShell.getState().pages ?? {};
  const had = picks?.map === at.map ? picks : undefined;
  const why = refused(at, had, !!outline && !outline.sorted);
  if (why) {
    toast.info(why);
    // Shows those picked, where they become a zone or are dropped.
    if (had) await openRoom(panel, had);
    return;
  }

  const { id, ...where } = at;
  const ids = had?.ids.includes(id)
    ? had.ids.filter((x) => x !== id)
    : [...(had?.ids ?? []), id];
  put(ids.length > 0 ? { ...where, ids } : undefined);
  await openRoom(panel, at);
}

/** Why `at` can't be picked beside `had`, if it can't. */
function refused(at: PickAt, had: ZonePicks | undefined, drawing: boolean) {
  if (drawing) return "Save or cancel the outline first";
  if (at.floor !== null && at.room === null)
    return "The game has this floor in no room";
  if (!had) return null;
  if (had.room !== at.room)
    return `Those picked are in room ${had.room}, and this is in room ${at.room}: a zone lies in one room`;
  if (had.floor !== at.floor)
    return `Those picked are on ${had.floor}, and this is on ${at.floor}: a zone lies on one floor`;
  return null;
}

/** Opens the card of the room `at` is in, unless one of its zones' is. */
async function openRoom(panel: PanelState, at: Pick<PickAt, "map" | "room">) {
  const { rooms } = await roomsNow(panel);
  const own = rooms.find(
    (r) => r.part === "a" && (at.room === null || r.room === at.room),
  );
  const open = roomOf(useChecks.getState().picked ?? "");
  if (own && (open?.map !== at.map || open.room !== own.room))
    openPart({ map: at.map, room: own.room, part: "a" });
}

/** Joins the floor zones picked into a new zone's outline in `room`, its
 * corners to drag, to be named at its save. */
export async function joinPicks({ leaf, room }: DevRoom) {
  const picks = useShell.getState().pages?.picks;
  if (!picks) return;
  const { map, floor, ids } = picks;
  const { rings, at } = await call(commands.devJoinZones(map, ids));
  startOutline(
    {
      map,
      leaf,
      room,
      zone: null,
      floor,
      at: [at[0] ?? 0, at[1] ?? 0, at[2] ?? 0],
    },
    ringsOf(rings),
  );
  openPart({ map, room, part: "a" });
}
