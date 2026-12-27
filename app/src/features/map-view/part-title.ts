import type { DevRoom } from "@/bindings";
import type { PanelState } from "@/features/map-view/panel-store";
import { partName, type RoomAt } from "@/features/map-view/rooms-data";
import { aged, shownArea } from "@/features/map-view/shown-area";
import { isDungeon } from "@/lib/map/levels";

/** What a part is called. Only one with an outline is a zone. */
export function kindOf({
  part,
  outline,
  stays,
}: Pick<DevRoom, "part" | "outline" | "stays">) {
  if (part === "a") return "room";
  if (outline.length > 0) return "zone";
  return stays ? "place" : "piece";
}

const KINDS = { room: "Room", zone: "Zone", place: "Place", piece: "Piece" };

/** A part by its name, or by what it is and its number. */
export const nameOf = (room: DevRoom) =>
  room.part_name ?? `${KINDS[kindOf(room)]} ${partName(room.room, room.part)}`;

/** A part's card's title: its name, a room's own its area's on the
 * overworld, with the age there. */
export function titleOf(s: PanelState, room: DevRoom) {
  const area = shownArea(s);
  const itself = area && !isDungeon(area) ? area.label : room.name;
  const name = room.part === "a" ? (room.part_name ?? itself) : nameOf(room);
  return area ? aged(s, area, name) : name;
}

/** What a part's card is titled before its map's rooms are read. */
export const numberOf = (at: RoomAt) => `Room ${partName(at.room, at.part)}`;
