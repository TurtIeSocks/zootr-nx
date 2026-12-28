import { useEffect } from "react";
import {
  commands,
  type DevRoom,
  type MapShape,
  type MapShown,
} from "@/bindings";
import {
  paintChanged,
  paintNow,
  paintOf,
  paintOn,
  setBase,
  setPaint,
} from "@/features/map-view/paint-tool";
import {
  isPart,
  partLabel,
  type RoomAt,
  roomKey,
  roomOf,
  useRooms,
} from "@/features/map-view/rooms-data";
import { zoneFloor } from "@/features/map-view/view-3d";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import type { PaintedZone } from "@/stores/moments-pages";
import { readSquares } from "./squares";

/** `zone`'s outline, on its own floor, none without one. */
export const shapeOf = (zone: DevRoom | undefined): MapShape | null =>
  zone && zone.outline.length > 0
    ? { rings: zone.outline, on: zoneFloor(zone.heights, zone.height) }
    : null;

/** The outlines of `rooms`' zones, but for the one the paint changes. */
export function othersOf(rooms: DevRoom[]): MapShape[] {
  const mine = paintNow()?.zone;
  return rooms
    .filter((z) => !mine || !isPart(z, mine))
    .flatMap((z) => shapeOf(z) ?? []);
}

/** The zone picked on `map`, if the editor can change it. */
function zonePicked(
  rooms: DevRoom[],
  map: string,
  at: RoomAt | null,
): PaintedZone | undefined {
  if (!at || at.map !== map || at.part === "a") return;
  if (!rooms.some((z) => isPart(z, at) && z.drawn)) return;
  return { ...at, label: partLabel(rooms, at.room, at.part) };
}

/** Has the paint be on area `area`'s ground while `shown`, and on the zone
 * picked, whose ground shows painted. Another pick leaves paint not saved
 * yet alone. Subscribes to the map's zones and to the pick. */
export function usePickedZone(area: string, map: string, shown: MapShown) {
  const picked = useChecks((s) => s.picked);

  const rooms = useRooms(map);

  const zones = rooms.status === "ok" ? rooms.data.rooms : null;
  const state = JSON.stringify(shown);
  // Another floor or water level of a dungeon keeps the paint.
  const on = JSON.stringify([area, shown.child]);

  useEffect(() => {
    paintOn(on);
    const now = paintNow();
    if (now?.tool === "gaps") return;
    if (!now || !zones || now.saving || paintChanged(now)) return;
    const zone = zonePicked(zones, map, roomOf(picked ?? ""));
    const had = now.zone;
    if (zone && had && roomKey(zone) === roomKey(had)) setPaint({ zone });
    else paintOf(zone);
    if (!zone) return;
    const shape = shapeOf(zones.find((z) => isPart(z, zone)));
    if (!shape) return setBase(zone, new Float32Array());
    readSquares(commands.mapPainted(area, JSON.parse(state) as MapShown, shape))
      .then((body) => setBase(zone, body))
      .catch((e) => {
        toast.error(e);
        if (paintNow()?.zone === zone) paintOf(undefined);
      });
  }, [on, state, area, map, zones, picked]);
}
