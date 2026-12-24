import { commands, type GameRoom } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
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

/** Which box turns the Rooms (game) layer on: dev mode has its own, on
 * from the start. The minimap has no boxes to turn it off by, and keeps
 * the plain one. */
export const useGameRoomsLayer = () =>
  usePanel((s) => (s.dev.on && !s.bare ? "mapDevGameRooms" : "mapGameRooms"));
