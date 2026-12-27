import { type Area, commands, type GameRoom } from "@/bindings";
import { useDebugLayer } from "@/features/map-view/debug-layers";
import { call } from "@/lib/api";
import { isDungeon, isRoom, type Level } from "@/lib/map/levels";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadGameRooms = onceEach((dungeon) =>
  call(commands.mapGameRooms(dungeon)),
);

/** Dungeon `dungeon`'s rooms as the game's map draws them, by floor: none
 * for a map that's no dungeon's. */
export const useGameRooms = (
  dungeon: string,
): Loaded<Record<string, GameRoom[]>> => useLoad(loadGameRooms, dungeon, true);

/** The dungeon {@link useGameRooms} reads for `area`, by its picture, or
 * empty off a dungeon. A grotto's plan is a piece of its area's map. */
export const dungeonOf = (area: Area) =>
  isDungeon(area) && !isRoom(area) ? (area.pictures[0] ?? "") : "";

/** No floor's rooms, one array so nothing redraws for it. */
const NO_ROOMS: GameRoom[] = [];

/** The rooms on floor `floor` of `dungeon`, none before they're read. */
export function useFloorRooms(dungeon: string, floor: string): GameRoom[] {
  const rooms = useGameRooms(dungeon);

  return (rooms.status === "ok" && rooms.data[floor]) || NO_ROOMS;
}

/** Whether the Rooms layer draws on `level`: over a dungeon's floor. */
export function useGameRoomsShown(area: Area | undefined, level: Level) {
  const on = useDebugLayer("mapGameRooms");

  return on && !!area && isDungeon(area) && level.floor !== null;
}
