import { memo, useMemo } from "react";
import type { Area } from "@/bindings";
import { GameLinks } from "@/features/map-view/game-links";
import {
  useGameRooms,
  useGameRoomsLayer,
} from "@/features/map-view/game-rooms-data";
import { usePanel } from "@/features/map-view/panel-store";
import {
  openPart,
  ringsPath,
  roomKey,
  tint,
} from "@/features/map-view/rooms-data";
import { isDungeon, type Level } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** Props for {@link GameRooms}. */
interface GameRoomsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
  /** Opens another level: a pit's dot opens the floor below. */
  onLevel: (level: Level) => void;
}

/** The Rooms (game) layer (derive from rooms spec, step 1): a dungeon
 * floor's rooms as the game's map draws them, from its room mask, while
 * its box is on. */
export function GameRooms({ area, level, r, onLevel }: GameRoomsProps) {
  const layer = useGameRoomsLayer();

  const on = useUi((s) => s[layer]);

  if (!on || !area || !isDungeon(area) || !level.floor) return null;

  return (
    <RoomsDrawn
      dungeon={area.pictures[0]}
      map={area.maps[0]}
      floor={level.floor}
      r={r}
      level={level}
      onLevel={onLevel}
    />
  );
}

/** Props for {@link RoomsDrawn}. */
interface RoomsDrawnProps {
  dungeon: string;
  /** The dungeon's map, by Banc param name, for its links. */
  map: string | null;
  floor: string;
  r: number;
  level: Level;
  onLevel: (level: Level) => void;
}

/** Each room on the floor tinted by its number and outlined, then the
 * links between them, then each named at its label point. Memoized: the map redraws on every pan, which
 * changes none of this. */
const RoomsDrawn = memo(function RoomsDrawn({
  dungeon,
  map,
  floor,
  r,
  level,
  onLevel,
}: RoomsDrawnProps) {
  const rooms = useGameRooms(dungeon);

  // Kept: a zoom redraws the layer with a new `r` and the same rooms.
  const shapes = useMemo(
    () =>
      rooms.status === "ok"
        ? (rooms.data[floor] ?? []).map((g) => ({
            ...g,
            d: ringsPath(g.outline),
            tint: tint(g.room, "a"),
          }))
        : [],
    [rooms, floor],
  );

  return (
    <g data-game-rooms className="pointer-events-none">
      {shapes.map((s) => (
        <GameRoomPath
          key={s.room}
          map={map}
          room={s.room}
          d={s.d}
          tint={s.tint}
          r={r}
        />
      ))}
      {map && (
        <GameLinks
          map={map}
          floor={floor}
          r={r}
          level={level}
          onLevel={onLevel}
        />
      )}
      {shapes.map((s) => (
        <text
          key={s.room}
          x={s.label[0] ?? 0}
          y={s.label[1] ?? 0}
          fontSize={r * 0.9}
          textAnchor="middle"
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={r * 0.3}
          paintOrder="stroke"
          fill={s.tint}
          className="font-semibold"
        >
          {s.name ? `${s.room} ${s.name}` : s.room}
        </text>
      ))}
    </g>
  );
});

/** Props for {@link GameRoomPath}. */
interface GameRoomPathProps {
  map: string | null;
  room: number;
  d: string;
  tint: string;
  r: number;
}

/** A room's floor as the game draws it, which in dev mode opens the room
 * itself (hand-owned places spec, C3), and is brighter while its card is
 * open. Subscribes to dev mode and whether it's picked. */
function GameRoomPath({ map, room, d, tint, r }: GameRoomPathProps) {
  const dev = usePanel((s) => s.dev.on);

  const at = map ? { map, room, part: "a" } : null;
  const key = at && roomKey(at);

  const lit = useChecks((s) => key !== null && s.picked === key);

  const open = dev && at ? () => openPart(at) : undefined;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a floor has no box to focus; this is the mouse's target
    <path
      data-game-room={room}
      d={d}
      fill={tint}
      fillOpacity={lit ? 0.4 : 0.22}
      fillRule="evenodd"
      stroke={tint}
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
