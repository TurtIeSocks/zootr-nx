import type { MapState, Row, Stone } from "@/bindings";
import { LockedBadge } from "@/features/map-view/locked-badge";
import { rowsOf } from "@/features/map-view/pin-rows";
import { Placed } from "@/features/map-view/placed";
import { unseenNote } from "@/features/map-view/unseen-note";
import { isCounted, isDone } from "@/lib/checks/rows";
import {
  counted,
  type Level,
  levelFor,
  pinsAt,
  unreadAt,
  WORLD_SIZE,
} from "@/lib/map/levels";

/** Props for {@link AreaBadges}. */
interface AreaBadgesProps {
  state: MapState;
  level: Level;
  /** Areas, by name, drawn without their pictures. */
  hidden?: Set<string>;
  /** Every row by hash, for the counts. */
  allByHash: Map<string, Row>;
  /** The seed's gossip stones: those not yet read count as hints. */
  stones: Stone[];
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
  onLevel: (level: Level) => void;
}

/** A badge on the world map for each area with a spot there and a map at
 * the age shown, its count of the checks left and the hints not yet read:
 * 0 where none are, so every area still opens. A padlock marks one logic
 * says Link can't get into. */
export function AreaBadges({
  state,
  level,
  hidden,
  allByHash,
  stones,
  r,
  onLevel,
}: AreaBadgesProps) {
  return state.areas.map((a) => {
    // An area with no map at this age has nothing to open.
    if (!a.world || !a.maps[level.age]) return null;
    // An area Show hides keeps its badge, but not its count.
    const unseen = !!hidden?.has(a.name);
    const shown = unseen ? [] : rowsOf(pinsAt(state, a, level.age), allByHash);
    const hints = unseen ? 0 : unreadAt(state, a, level.age, stones).length;
    const checks = shown.filter((r) => isCounted(r) && !isDone(r)).length;
    const [u, v] = a.world;
    return (
      <Placed
        key={a.name}
        at={[(u ?? 0) * WORLD_SIZE[0], 0, (v ?? 0) * WORLD_SIZE[1]]}
      >
        <LockedBadge
          map={a.maps[level.age]}
          age={level.age}
          rows={shown}
          hints={hints}
          r={r * 1.6}
          text={unseen ? "?" : String(checks + hints)}
          label={
            unseen
              ? `${a.label}, ${unseenNote(a)}`
              : counted(a.label, checks, hints)
          }
          onOpen={() => onLevel(levelFor(state, a, level.age))}
        />
      </Placed>
    );
  });
}
