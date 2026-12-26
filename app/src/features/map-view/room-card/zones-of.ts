import type { DevRoom } from "@/bindings";
import { nameOf } from "@/features/map-view/room-card/part-title";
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
  /** A place of its own, which Clear keeps. */
  stays: boolean;
}

/** The zones of `room`'s room, the room itself first. */
export const zonesOf = (rooms: DevRoom[], room: DevRoom): ZoneOption[] =>
  rooms
    .filter((r) => r.leaf === room.leaf)
    .map((r) => ({
      id: r.part,
      label: r.part === "a" ? "The room itself" : nameOf(r),
      outline: ringsOf(r.outline),
      floor: r.floor,
      stays: r.stays,
    }));
