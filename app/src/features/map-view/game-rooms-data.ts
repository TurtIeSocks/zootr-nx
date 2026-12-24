import { type Area, commands, type GameRoom } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { call } from "@/lib/api";
import { isDungeon, type Level } from "@/lib/map/levels";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";
import { useUi } from "@/stores/ui";

const loadGameRooms = onceEach((dungeon) =>
  call(commands.mapGameRooms(dungeon)),
);

/** Dungeon `dungeon`'s rooms as the game's map draws them, by floor: none
 * for a map that's no dungeon's. */
export const useGameRooms = (
  dungeon: string,
): Loaded<Record<string, GameRoom[]>> => useLoad(loadGameRooms, dungeon, true);

/** Which box turns the Rooms (game) layer on: dev mode has its own, on
 * from the start. The minimap has no boxes to turn it off by, and keeps
 * the plain one. */
export const useGameRoomsLayer = () =>
  usePanel((s) => (s.dev.on && !s.bare ? "mapDevGameRooms" : "mapGameRooms"));

/** No floor's rooms, one array so nothing redraws for it. */
const NO_ROOMS: GameRoom[] = [];

/** The rooms on floor `floor` of `dungeon`, none before they're read. */
export function useFloorRooms(dungeon: string, floor: string): GameRoom[] {
  const rooms = useGameRooms(dungeon);

  return (rooms.status === "ok" && rooms.data[floor]) || NO_ROOMS;
}

/** Whether the Rooms (game) layer draws on `level`: its box is on, over a
 * dungeon's floor. */
export function useGameRoomsShown(area: Area | undefined, level: Level) {
  const layer = useGameRoomsLayer();

  const on = useUi((s) => s[layer]);

  return on && !!area && isDungeon(area) && level.floor !== null;
}
