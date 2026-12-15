import type { Area, MapState, Row } from "@/bindings";
import { LockedBadge } from "@/features/map-view/locked-badge";
import { rowsOf } from "@/features/map-view/pin-rows";
import { isCounted, isDone } from "@/lib/checks/rows";
import {
  type Box,
  inside,
  type Level,
  levelFor,
  pinsAt,
  roomsOf,
  xz,
} from "@/lib/map/levels";

/** Props for {@link RoomBadges}. */
interface RoomBadgesProps {
  state: MapState;
  level: Level;
  /** The area shown, the rooms' host. */
  area: Area;
  /** The level's picture. */
  frame: Box;
  /** Every row by hash, for the counts. */
  allByHash: Map<string, Row>;
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
  onLevel: (level: Level) => void;
}

/** A badge at the way into each room plan of an area's map (a grotto's
 * mouth, a room's door past the picture's edge): its count of checks
 * left, counted as an area's badge counts them (no gossip stone, no
 * excluded check), and a click opens its plan. */
export function RoomBadges({
  state,
  level,
  area,
  frame,
  allByHash,
  r,
  onLevel,
}: RoomBadgesProps) {
  return roomsOf(state, area, level.age)
    .filter((room) => room.door && inside(frame, ...xz({ at: room.door })))
    .map((room) => {
      const rows = rowsOf(pinsAt(state, room, level.age), allByHash);
      const [x, z] = xz({ at: room.door ?? [] });
      return (
        <LockedBadge
          key={room.name}
          map={room.maps[level.age]}
          age={level.age}
          rows={rows}
          x={x}
          z={z}
          r={r * 1.2}
          text={String(
            rows.filter((row) => isCounted(row) && !isDone(row)).length,
          )}
          label={room.label}
          onOpen={() => onLevel(levelFor(state, room, level.age, area))}
        />
      );
    });
}
