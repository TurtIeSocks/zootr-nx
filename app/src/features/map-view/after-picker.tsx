import type { MapState } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { FollowToggle } from "@/features/map-view/follow-toggle";
import { GLASS } from "@/features/map-view/glass";
import { usePanelStore } from "@/features/map-view/panel-store";
import {
  pickAfter,
  thaws,
  useAfter,
  useAfterFollows,
} from "@/features/map-view/use-after";
import { useThree } from "@/features/map-view/use-three";
import type { Level } from "@/lib/map/levels";
import { cn } from "@/lib/utils";

const SIDES = [
  { id: false, label: "Before" },
  { id: true, label: "After" },
] as const;

/** Props for {@link AfterPicker}. */
interface AfterPickerProps {
  state: MapState;
  level: Level;
}

/** Shows an area the Water Temple's end changes as it is before or after it,
 * under the mark that follows the running game: in 3D alone, for its picture
 * is the same. One pick for all of them. */
export function AfterPicker(props: AfterPickerProps) {
  const three = useThree();

  if (!three || !thaws(props.state, props.level)) return null;

  return (
    <>
      <AfterMark state={props.state} />
      <Tooltip>
        <TooltipTrigger asChild>
          <div>
            <Sides {...props} />
          </div>
        </TooltipTrigger>
        <TooltipContent side="right">
          Before or after the Water Temple is done
        </TooltipContent>
      </Tooltip>
    </>
  );
}

/** Follows the running game, or keeps what it shows. */
function AfterMark({ state }: { state: MapState }) {
  const follows = useAfterFollows(state);

  const store = usePanelStore();

  if (follows === undefined) return null;

  return (
    <FollowToggle
      follows={follows}
      onToggle={() =>
        pickAfter(state, follows ? store.getState().after : undefined)
      }
    />
  );
}

/** Before, or after. */
function Sides({ state, level }: AfterPickerProps) {
  const after = useAfter(state, level);

  return (
    <Segmented
      vertical
      aria-label="Water Temple"
      className={cn(GLASS, "rounded-sm")}
      options={SIDES}
      value={after}
      onValueChange={(to) => pickAfter(state, to)}
    />
  );
}
