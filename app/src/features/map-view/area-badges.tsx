import type { MapState, Row } from "@/bindings";
import { Badge } from "@/features/map-view/badge";
import { rowsOf } from "@/features/map-view/pin-rows";
import { unseenNote } from "@/features/map-view/unseen-note";
import { isCounted, isDone } from "@/lib/checks/rows";
import { type Level, levelFor, pinsAt, WORLD_SIZE } from "@/lib/map/levels";

/** Props for {@link AreaBadges}. */
interface AreaBadgesProps {
  state: MapState;
  level: Level;
  /** Areas, by name, drawn without their pictures. */
  hidden?: Set<string>;
  /** Every row by hash, for the counts. */
  allByHash: Map<string, Row>;
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
  onLevel: (level: Level) => void;
}

/** A badge on the world map for each area holding checks, its count of
 * those left. */
export function AreaBadges({
  state,
  level,
  hidden,
  allByHash,
  r,
  onLevel,
}: AreaBadgesProps) {
  return state.areas.map((a) => {
    if (!a.world) return null;
    // An area Show hides keeps its badge, but not its count.
    const unseen = !!hidden?.has(a.name);
    const shown = unseen ? [] : rowsOf(pinsAt(state, a, level.age), allByHash);
    if (!unseen && shown.length === 0) return null;
    const [u, v] = a.world;
    return (
      <Badge
        key={a.name}
        rows={shown}
        x={(u ?? 0) * WORLD_SIZE[0]}
        z={(v ?? 0) * WORLD_SIZE[1]}
        r={r * 1.6}
        text={
          unseen
            ? "?"
            : String(shown.filter((r) => isCounted(r) && !isDone(r)).length)
        }
        label={unseen ? `${a.label}, ${unseenNote(a)}` : a.label}
        onOpen={() => onLevel(levelFor(state, a, level.age))}
      />
    );
  });
}
