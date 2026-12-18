import { commands, type GameRoom } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadGameRooms = onceEach((dungeon) =>
  call(commands.mapGameRooms(dungeon)),
);

/** Dungeon `dungeon`'s rooms as the game's map draws them, by floor. */
export const useGameRooms = (
  dungeon: string,
): Loaded<Record<string, GameRoom[]>> => useLoad(loadGameRooms, dungeon, true);
