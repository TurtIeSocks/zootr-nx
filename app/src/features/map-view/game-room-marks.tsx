import { memo } from "react";
import type { Area } from "@/bindings";
import { GameLinks } from "@/features/map-view/game-links";
import {
  useFloorRooms,
  useGameRoomsShown,
} from "@/features/map-view/game-rooms-data";
import { MapText } from "@/features/map-view/map-text";
import { OnFloor } from "@/features/map-view/on-floor";
import { tint } from "@/features/map-view/rooms-data";
import type { Level } from "@/lib/map/levels";

/** Props for {@link GameRoomMarks}. */
interface GameRoomMarksProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
  /** Opens another level: a pit's dot opens the floor below. */
  onLevel: (level: Level) => void;
}

/** The Rooms layer's marks (derive from rooms spec, step 1), over
 * its floors and the zones on them: the links between a dungeon floor's
 * rooms, then each room's number and name. */
export function GameRoomMarks({ area, level, r, onLevel }: GameRoomMarksProps) {
  const on = useGameRoomsShown(area, level);

  if (!on || !area || !level.floor) return null;

  return (
    <g data-game-room-marks className="pointer-events-none">
      {area.maps[0] && (
        <GameLinks
          map={area.maps[0]}
          floor={level.floor}
          r={r}
          level={level}
          onLevel={onLevel}
        />
      )}
      <Names dungeon={area.pictures[0]} floor={level.floor} r={r} />
    </g>
  );
}

/** Props for {@link Names}. */
interface NamesProps {
  dungeon: string;
  floor: string;
  r: number;
}

/** Each room named at its label point. Memoized: the map redraws on every
 * pan, which changes none of this. */
const Names = memo(function Names({ dungeon, floor, r }: NamesProps) {
  const rooms = useFloorRooms(dungeon, floor);

  return rooms.map((g) => (
    <OnFloor
      key={g.room}
      at={[g.label[0] ?? 0, g.label[1] ?? 0]}
      on={{ floor }}
    >
      <MapText r={r} fill={tint(g.room, "a")}>
        {g.name ? `${g.room} ${g.name}` : g.room}
      </MapText>
    </OnFloor>
  ));
});
