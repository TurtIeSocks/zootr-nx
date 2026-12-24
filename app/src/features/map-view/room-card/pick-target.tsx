import type { DoorEnd } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { askMap, dropMapPick } from "@/features/map-view/map-pick";
import { useAskId } from "@/features/map-view/room-card/use-ask-id";
import { useShell } from "@/stores/shell";

/** Props for {@link PickTarget}. */
interface PickTargetProps {
  map: string;
  /** Takes the room or zone clicked, or says why a link can't go there. */
  take: (at: DoorEnd) => string | undefined;
}

/** Picks where a new link goes by a click on the map, on any floor. It
 * subscribes to whether it's the one asking. */
export function PickTarget({ map, take }: PickTargetProps) {
  const asker = useShell((s) => s.pages?.mapPick?.by);

  const id = useAskId();

  const asking = asker === id;

  return (
    <GhostButton
      className="h-6 px-1.5 text-[11px]"
      aria-pressed={asking}
      onClick={() =>
        asking ? dropMapPick(id) : askMap({ map, by: id, want: "part", take })
      }
    >
      {asking ? "Cancel" : "Pick on the map"}
    </GhostButton>
  );
}
