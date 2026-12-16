import { commands, type GameRoom } from "@/bindings";
import { call } from "@/lib/api";
import { type Loaded, useLoad } from "@/lib/use-load";

/** Each dungeon's read, once a session: the dump doesn't change under it.
 * A failed read is asked again next time. */
const read = new Map<string, Promise<Record<string, GameRoom[]>>>();

function loadGameRooms(dungeon: string) {
  const had = read.get(dungeon);
  if (had) return had;
  const load = call(commands.mapGameRooms(dungeon));
  read.set(dungeon, load);
  load.catch(() => read.get(dungeon) === load && read.delete(dungeon));
  return load;
}

/** Dungeon `dungeon`'s rooms as the game's map draws them, by floor. */
export const useGameRooms = (
  dungeon: string,
): Loaded<Record<string, GameRoom[]>> => useLoad(loadGameRooms, dungeon, true);
