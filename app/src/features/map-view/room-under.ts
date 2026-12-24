import type { DevRoom, GameRoom } from "@/bindings";
import { inRings } from "@/lib/map/rings";

/** The room a zone drawn from `p` is in, or why none can be. A dungeon
 * floor's rooms are `drawn`, as the game's map outlines them. Elsewhere,
 * with none, the map has one room. */
export function roomUnder(
  rooms: DevRoom[],
  drawn: GameRoom[] | null,
  p: [number, number],
): DevRoom | string {
  const game = drawn?.find((g) => inRings(g.outline, p));
  if (drawn && !game) return "No room there: put the first corner in a room";
  const own = rooms.find(
    (r) => r.part === "a" && (!game || r.room === game.room),
  );
  if (!own)
    return game
      ? `Logic doesn't have room ${game.room}`
      : "Logic doesn't have this map";
  return own.drawn ? own : "Move this place first";
}
