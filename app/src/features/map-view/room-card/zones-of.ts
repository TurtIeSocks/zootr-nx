import type { DevRoom } from "@/bindings";
import { partName } from "@/features/map-view/rooms-data";
import { type Rings, ringsOf } from "@/lib/map/rings";

/** A zone of a room, or the room itself, as a select offers it. */
export interface ZoneOption {
  /** Its key: `a` for the room itself. */
  id: string;
  label: string;
  /** Its outline drawn by hand: empty where it floods. */
  outline: Rings;
  /** The dungeon floor its outline is drawn on. */
  floor: string | null;
}

/** The zones of `room`'s room, the room itself first. */
export const zonesOf = (rooms: DevRoom[], room: DevRoom): ZoneOption[] =>
  rooms
    .filter((r) => r.leaf === room.leaf)
    .map((r) => ({
      id: r.part,
      label:
        r.part === "a"
          ? "The room itself"
          : (r.part_name ?? `Zone ${partName(r.room, r.part)}`),
      outline: ringsOf(r.outline),
      floor: r.floor,
    }));

/** How the card names part `part` of room `room` among `rooms`. */
export function partLabel(rooms: DevRoom[], room: number, part: string) {
  const r = rooms.find((x) => x.room === room && x.part === part);
  const named = r?.part_name ?? (part === "a" ? r?.name : null);
  return named ? `${partName(room, part)} ${named}` : partName(room, part);
}
