import { memo } from "react";
import type { Area, MapShape } from "@/bindings";
import {
  useFloorRooms,
  useGameRoomsShown,
} from "@/features/map-view/game-rooms-data";
import { Patch } from "@/features/map-view/patch";
import { openPart, roomKey, tint } from "@/features/map-view/rooms-data";
import type { Level } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";

/** Props for {@link GameRooms}. */
interface GameRoomsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
}

/** The Rooms layer (derive from rooms spec, step 1): a dungeon
 * floor's rooms as the game's map draws them, from its room mask, while
 * its box is on. Their names and links draw over the zones on them
 * (`GameRoomMarks`). */
export function GameRooms({ area, level, r }: GameRoomsProps) {
  const on = useGameRoomsShown(area, level);

  if (!on || !area || !level.floor) return null;

  return (
    <Floors
      dungeon={area.pictures[0]}
      map={area.maps[0]}
      floor={level.floor}
      r={r}
    />
  );
}

/** Props for {@link Floors}. */
interface FloorsProps {
  dungeon: string;
  /** The dungeon's map, by Banc param name, for its rooms' cards. */
  map: string | null;
  floor: string;
  r: number;
}

/** Each room on the floor tinted by its number and outlined. Memoized: the
 * map redraws on every pan, which changes none of this. */
const Floors = memo(function Floors({ dungeon, map, floor, r }: FloorsProps) {
  const rooms = useFloorRooms(dungeon, floor);

  return (
    <g data-game-rooms className="pointer-events-none">
      {rooms.map((g) => (
        <GameRoomPath
          key={g.room}
          map={map}
          room={g.room}
          floor={floor}
          rings={g.outline}
          r={r}
        />
      ))}
    </g>
  );
});

/** Props for {@link GameRoomPath}. */
interface GameRoomPathProps {
  map: string | null;
  room: number;
  floor: string;
  rings: MapShape["rings"];
  r: number;
}

/** A room's floor as the game draws it, which opens the room itself
 * (hand-owned places spec, C3), and is brighter while its card is open.
 * Subscribes to whether it's picked. */
function GameRoomPath({ map, room, floor, rings, r }: GameRoomPathProps) {
  const at = map ? { map, room, part: "a" } : null;
  const key = at && roomKey(at);

  const lit = useChecks((s) => key !== null && s.picked === key);

  const open = at ? () => openPart(at) : undefined;
  const colour = tint(room, "a");

  return (
    <Patch
      data-game-room={room}
      rings={rings}
      on={{ floor }}
      color={colour}
      fillOpacity={lit ? 0.4 : 0.22}
      lift={open && 0.32}
      strokeWidth={r * (lit ? 0.3 : 0.12)}
      className={open && "pointer-events-auto cursor-pointer"}
      onClick={open}
    />
  );
}
