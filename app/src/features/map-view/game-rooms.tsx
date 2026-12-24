import { memo } from "react";
import type { Area } from "@/bindings";
import {
  useFloorRooms,
  useGameRoomsShown,
} from "@/features/map-view/game-rooms-data";
import { usePanel } from "@/features/map-view/panel-store";
import {
  openPart,
  ringsPath,
  roomKey,
  tint,
} from "@/features/map-view/rooms-data";
import type { Level } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";

/** Props for {@link GameRooms}. */
interface GameRoomsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
}

/** The Rooms (game) layer (derive from rooms spec, step 1): a dungeon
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
          d={ringsPath(g.outline)}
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
  d: string;
  r: number;
}

/** A room's floor as the game draws it, which in dev mode opens the room
 * itself (hand-owned places spec, C3), and is brighter while its card is
 * open. Subscribes to dev mode and whether it's picked. */
function GameRoomPath({ map, room, d, r }: GameRoomPathProps) {
  const dev = usePanel((s) => s.dev.on);

  const at = map ? { map, room, part: "a" } : null;
  const key = at && roomKey(at);

  const lit = useChecks((s) => key !== null && s.picked === key);

  const open = dev && at ? () => openPart(at) : undefined;
  const colour = tint(room, "a");

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a floor has no box to focus; this is the mouse's target
    <path
      data-game-room={room}
      d={d}
      fill={colour}
      fillOpacity={lit ? 0.4 : 0.22}
      fillRule="evenodd"
      stroke={colour}
      strokeWidth={r * (lit ? 0.3 : 0.12)}
      strokeLinejoin="round"
      className={
        open
          ? "pointer-events-auto cursor-pointer hover:[fill-opacity:0.32]"
          : undefined
      }
      onClick={open}
    />
  );
}
