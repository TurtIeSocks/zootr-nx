import { memo, useMemo } from "react";
import type { Area } from "@/bindings";
import { GameLinks } from "@/features/map-view/game-links";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import { ringsPath, tint } from "@/features/map-view/rooms-data";
import { isDungeon, type Level } from "@/lib/map/levels";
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
  const on = useUi((s) => s.mapGameRooms);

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
        <path
          key={s.room}
          d={s.d}
          fill={s.tint}
          fillOpacity={0.22}
          fillRule="evenodd"
          stroke={s.tint}
          strokeWidth={r * 0.12}
          strokeLinejoin="round"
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
