import type { DevRoom } from "@/bindings";
import type { PanelState } from "@/features/map-view/panel-store";
import { partName, type RoomAt } from "@/features/map-view/rooms-data";
import { areaOf, isDungeon } from "@/lib/map/levels";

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

/** The area panel `s` shows, a room plan's the one it opens from. */
function hostOf({ state, level }: PanelState) {
  const area = areaOf(state, level);
  return area?.host ? state.areas.find((a) => a.name === area.host) : area;
}

/** A part's card's title: its name, a room's own its area's on the
 * overworld, where each age has a map and the title says which. */
export function titleOf(s: PanelState, room: DevRoom) {
  const area = hostOf(s);
  const main = room.part === "a";
  if (!area || isDungeon(area))
    return main ? (room.part_name ?? room.name) : nameOf(room);
  const name = main ? (room.part_name ?? area.label) : nameOf(room);
  const [child, adult] = area.maps;
  return child === adult
    ? name
    : `${name} (${s.level.age ? "adult" : "child"})`;
}

/** What a part's card is titled before its map's rooms are read. */
export const numberOf = (at: RoomAt) => `Room ${partName(at.room, at.part)}`;
