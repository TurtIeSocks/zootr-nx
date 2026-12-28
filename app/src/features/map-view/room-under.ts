import type { DevRoom, GameRoom } from "@/bindings";
import { GIVE, type View3d, zoneFloor } from "@/features/map-view/view-3d";
import type { ZoneHome } from "@/features/map-view/zone-save";
import { type Corner, inRings } from "@/lib/map/rings";

/** The room at `p`, or why none there can be edited. A dungeon
 * floor's rooms are `drawn`, as the game's map outlines them. Elsewhere,
 * with none, the map has one room. */
export function roomUnder(
  rooms: DevRoom[],
  drawn: GameRoom[] | null,
  p: Corner,
): DevRoom | string {
  const game = drawn?.find((g) => inRings(g.outline, p));
  if (drawn && !game) return "No room there: click in one";
  const own = rooms.find(
    (r) => r.part === "a" && (!game || r.room === game.room),
  );
  if (!own)
    return game
      ? `Logic doesn't have room ${game.room}`
      : "Logic doesn't have this map";
  return own.drawn ? own : "Move this place first";
}

/** Where a new zone started at `p` goes, on `floor` of map `map`, or why
 * none can: `drawn` is the dungeon's rooms by floor, none off one. */
export function homeAt(
  map: string,
  rooms: DevRoom[],
  drawn: Record<string, GameRoom[]> | null,
  floor: string | null,
  p: Corner,
): ZoneHome | string {
  const room = roomUnder(rooms, drawn && (drawn[floor ?? ""] ?? []), p);
  return typeof room === "string"
    ? room
    : { map, leaf: room.leaf, room: room.room, floor };
}

/** The zone drawn round `p` on `floor`, or else the room there, or why
 * neither can be edited. An area shows no floor, though its zones are saved
 * on one. */
export function partUnder(
  rooms: DevRoom[],
  drawn: GameRoom[] | null,
  floor: string | null,
  p: Corner,
): DevRoom | string {
  const room = roomUnder(rooms, drawn, p);
  if (typeof room === "string") return room;
  const zone = rooms.find(
    (r) =>
      r.leaf === room.leaf &&
      (floor === null || r.floor === floor) &&
      inRings(r.outline, p),
  );
  return zone ?? room;
}

/** `rooms` without the zones over or under `p` on the 3D map: those drawn
 * round it whose floor there is another. */
export async function onFloorOf(
  rooms: DevRoom[],
  p: Corner,
  view: View3d | null,
): Promise<DevRoom[]> {
  const [x, z, y] = p;
  if (!view || y === undefined) return rooms;
  const there = await Promise.all(
    rooms.map(async ({ outline, heights, height }) => {
      if (!inRings(outline, p)) return true;
      const on = await view.stand([x, z], zoneFloor(heights, height));
      return Math.abs(on - y) <= GIVE;
    }),
  );
  return rooms.filter((_, i) => there[i]);
}
