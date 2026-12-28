import type { Area, HintSource, MapState, Row } from "@/bindings";
import { LockedBadge } from "@/features/map-view/locked-badge";
import { rowsOf } from "@/features/map-view/pin-rows";
import { Placed } from "@/features/map-view/placed";
import { isCounted, isDone } from "@/lib/checks/rows";
import {
  type Box,
  counted,
  inside,
  type Level,
  levelFor,
  pinsAt,
  roomsOf,
  unreadAt,
  xyz,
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
  /** The seed's hints: a badge counts those not yet read. */
  hints: HintSource[];
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
  onLevel: (level: Level) => void;
}

/** A badge at the way into each room plan of an area's map (a grotto's
 * mouth, a room's door past the picture's edge): its count of checks left
 * and hints not yet read, counted as an area's badge counts them (no
 * excluded check), and a click opens its plan. */
export function RoomBadges({
  state,
  level,
  area,
  frame,
  allByHash,
  hints,
  r,
  onLevel,
}: RoomBadgesProps) {
  return roomsOf(state, area, level.age)
    .filter((room) => room.door && inside(frame, ...xz({ at: room.door })))
    .map((room) => {
      const rows = rowsOf(pinsAt(state, room, level.age), allByHash);
      const unheard = unreadAt(state, room, level.age, hints).length;
      const checks = rows.filter((r) => isCounted(r) && !isDone(r)).length;
      return (
        <Placed key={room.name} at={xyz({ at: room.door ?? [] })}>
          <LockedBadge
            map={room.maps[level.age]}
            age={level.age}
            rows={rows}
            hints={unheard}
            r={r * 1.2}
            text={String(checks + unheard)}
            label={counted(room.label, checks, unheard)}
            onOpen={() => onLevel(levelFor(state, room, level.age, area))}
          />
        </Placed>
      );
    });
}
