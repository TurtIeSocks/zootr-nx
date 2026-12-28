import type { Area, DoorRow, HintSource, MapState, Row } from "@/bindings";
import { LockedBadge } from "@/features/map-view/locked-badge";
import { rowsOf } from "@/features/map-view/pin-rows";
import { Placed } from "@/features/map-view/placed";
import { RoomBadges } from "@/features/map-view/room-badges";
import { isDone } from "@/lib/checks/rows";
import {
  type Box,
  counted,
  inside,
  type Level,
  levelFor,
  unread,
  xyz,
  xz,
} from "@/lib/map/levels";

/** Props for {@link DoorBadges}. */
interface DoorBadgesProps {
  state: MapState;
  level: Level;
  /** The area shown, not a dungeon. */
  area: Area;
  /** The level's picture. */
  frame: Box;
  doors: DoorRow[];
  /** Every row by hash, for the counts. */
  allByHash: Map<string, Row>;
  /** The seed's hints: a badge counts those not yet read. */
  hints: HintSource[];
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
  onLevel: (level: Level) => void;
}

/** A badge on each door of an area's map, once seen: a dungeon's, its count
 * of checks left and hints not yet read. Its room plans' badges draw with
 * them. */
export function DoorBadges({
  state,
  level,
  area,
  frame,
  doors,
  allByHash,
  hints,
  r,
  onLevel,
}: DoorBadgesProps) {
  const dungeons = state.doors
    .filter((d) => d.map === area.maps[level.age] && inside(frame, ...xz(d)))
    .map((d) => {
      const row = doors.find((r) => r.id === d.id);
      const behind = row ? row.found : d.id;
      const dungeon = state.doors.find((x) => x.id === behind);
      const target = state.areas.find((a) => a.maps[0] === dungeon?.dungeon);
      const shown = dungeon
        ? rowsOf(
            state.pins.filter((p) => p.map === dungeon.dungeon),
            allByHash,
          )
        : [];
      const unheard = dungeon
        ? unread(
            hints,
            state.hints.filter((p) => p.map === dungeon.dungeon),
          ).length
        : 0;
      const checks = shown.filter((r) => !isDone(r)).length;
      return (
        <Placed key={`${d.id}-${d.map}`} at={xyz(d)}>
          <LockedBadge
            map={dungeon?.dungeon}
            age={level.age}
            rows={shown}
            hints={unheard}
            r={r * 1.4}
            text={dungeon ? String(checks + unheard) : "?"}
            label={
              dungeon
                ? counted(dungeon.label, checks, unheard)
                : `${d.label} door, not yet seen`
            }
            onOpen={
              target
                ? () => onLevel(levelFor(state, target, level.age, area))
                : undefined
            }
          />
        </Placed>
      );
    });

  return (
    <>
      {dungeons}
      <RoomBadges
        state={state}
        level={level}
        area={area}
        frame={frame}
        allByHash={allByHash}
        hints={hints}
        r={r}
        onLevel={onLevel}
      />
    </>
  );
}
