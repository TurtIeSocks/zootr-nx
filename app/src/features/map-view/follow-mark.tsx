import type { MapState } from "@/bindings";
import { FollowToggle } from "@/features/map-view/follow-toggle";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useFollows } from "@/features/map-view/use-follows";
import { floorOf, pickByHand, waterKey } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Props for {@link FollowMark}. */
interface FollowMarkProps {
  state: MapState;
  level: Level;
}

/** Above a floor's pickers while the game says how it draws the floor:
 * pressed while the floor follows the game. A click stops following,
 * keeping the way shown, or follows again. */
export function FollowMark({ state, level }: FollowMarkProps) {
  const follows = useFollows(state, level);

  const store = usePanelStore();

  if (follows === undefined) return null;

  const toggle = () => {
    const at = floorOf(state, level);
    if (!at) return;
    if (!follows) {
      useShell.setPath(
        `pages.mapVariants.manual.${waterKey(state, at.dungeon)}`,
        undefined,
      );
      return;
    }
    const drawn = store.getState().following?.[at.dungeon]?.[at.floor.label];
    pickByHand(state, at.dungeon, at.floor.label, drawn?.water, drawn?.state);
  };

  return <FollowToggle follows={follows} onToggle={toggle} />;
}
