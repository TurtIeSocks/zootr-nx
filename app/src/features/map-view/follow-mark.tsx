import { Radio } from "lucide-react";
import type { MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { GLASS } from "@/features/map-view/glass";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useFollows } from "@/features/map-view/use-follows";
import { floorOf, pickByHand, waterKey } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { cn } from "@/lib/utils";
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

  const label = follows ? "Following the game" : "Follow the game";

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          size="icon-sm"
          variant={follows ? "selected" : "secondary"}
          aria-pressed={follows}
          aria-label="Follow the game"
          className={cn(GLASS, "rounded-sm")}
          onClick={toggle}
        >
          <Radio />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="right">{label}</TooltipContent>
    </Tooltip>
  );
}
