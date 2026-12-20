import type { DevRoom } from "@/bindings";
import { partName } from "@/features/map-view/rooms-data";

/** A zone of a room, or the room itself, as a select offers it. */
export interface ZoneOption {
  /** Its key: `a` for the room itself. */
  id: string;
  label: string;
  /** Its outline drawn by hand, x and z: empty where it floods. */
  outline: [number, number][];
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
      outline: r.outline.map(([x, z]): [number, number] => [x ?? 0, z ?? 0]),
    }));

/** How the card names part `part` of room `room` among `rooms`. */
export function partLabel(rooms: DevRoom[], room: number, part: string) {
  const r = rooms.find((x) => x.room === room && x.part === part);
  const named = r?.part_name ?? (part === "a" ? r?.name : null);
  return named ? `${partName(room, part)} ${named}` : partName(room, part);
}
