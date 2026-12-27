import type { DevRoom, GameRoom } from "@/bindings";
import { inRings } from "@/lib/map/rings";

/** The room at `p`, or why none there can be edited. A dungeon
 * floor's rooms are `drawn`, as the game's map outlines them. Elsewhere,
 * with none, the map has one room. */
export function roomUnder(
  rooms: DevRoom[],
  drawn: GameRoom[] | null,
  p: [number, number],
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

/** The zone drawn round `p` on `floor`, or else the room there, or why
 * neither can be edited. An area shows no floor, though its zones are saved
 * on one. */
export function partUnder(
  rooms: DevRoom[],
  drawn: GameRoom[] | null,
  floor: string | null,
  p: [number, number],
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
