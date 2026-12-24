import { partName, type RoomAt } from "@/features/map-view/rooms-data";

/** What a part is called: the room itself, or a zone of it. */
export const kindOf = (at: RoomAt) => (at.part === "a" ? "room" : "zone");

/** A part's card's title: its number, and its name if it has one. */
export const titleOf = (at: RoomAt, named?: string | null) =>
  `${kindOf(at) === "room" ? "Room" : "Zone"} ${partName(at.room, at.part)}${named ? ` · ${named}` : ""}`;
