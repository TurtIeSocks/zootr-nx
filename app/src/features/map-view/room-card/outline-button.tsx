import { Pentagon } from "lucide-react";
import type { DevRoom } from "@/bindings";
import { GhostButton, GhostIconButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { startOutline } from "@/features/map-view/outline-draft";
import { usePanelStore } from "@/features/map-view/panel-store";
import { floorOf } from "@/features/map-view/rooms-data";

/** Props for {@link OutlineButton}. */
interface OutlineButtonProps {
  map: string;
  /** The room itself. */
  room: DevRoom;
  /** The zone to outline, with its name and its outline if it has one;
   * none for a new zone. */
  zone?: { id: string; label: string; outline: [number, number][] };
}

/** Starts drawing a zone's outline on the floor shown: a zone's own,
 * its saved corners to drag, or a new zone's, named at the save. */
export function OutlineButton({ map, room, zone }: OutlineButtonProps) {
  const store = usePanelStore();

  const start = () =>
    startOutline(
      {
        map,
        leaf: room.leaf,
        room: room.room,
        zone: zone?.id ?? null,
        floor: floorOf(store.getState()),
      },
      zone?.outline,
    );
  const off = !room.drawn;

  return (
    <Tip tip={off ? "Move this place first" : null} wrap>
      {zone ? (
        <GhostIconButton
          aria-label={`Outline ${zone.label}`}
          disabled={off}
          onClick={start}
        >
          <Pentagon />
        </GhostIconButton>
      ) : (
        <GhostButton disabled={off} onClick={start}>
          <Pentagon /> Outline a zone
        </GhostButton>
      )}
    </Tip>
  );
}
