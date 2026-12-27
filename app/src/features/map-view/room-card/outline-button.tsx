import { Pentagon } from "lucide-react";
import type { DevRoom } from "@/bindings";
import { GhostIconButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { startOutline } from "@/features/map-view/outline-draft";
import { usePanelStore } from "@/features/map-view/panel-store";
import type { ZoneOption } from "@/features/map-view/room-card/zones-of";
import { floorOf, openPart } from "@/features/map-view/rooms-data";
import { step } from "@/features/map-view/use-follow";

/** Props for {@link OutlineButton}. */
interface OutlineButtonProps {
  map: string;
  /** The room itself. */
  room: DevRoom;
  /** The zone to outline, none for a new one. */
  zone?: ZoneOption;
  /** The button's words, none for an icon. */
  words?: string;
}

/** Starts drawing the outline of a new zone, or of one with none, on the
 * floor shown. One that has an outline shows its corners, on their floor,
 * which the map goes to: they're its card's to change. */
export function OutlineButton({ map, room, zone, words }: OutlineButtonProps) {
  const store = usePanelStore();

  const start = () => {
    const panel = store.getState();
    const shown = floorOf(panel);
    if (!zone?.outline.length)
      startOutline({
        map,
        leaf: room.leaf,
        room: room.room,
        zone: zone?.id ?? null,
        floor: shown,
      });
    else if (shown && zone.floor !== shown)
      step(panel.mode, {
        type: "pick",
        level: { ...panel.level, floor: zone.floor },
      });
    if (zone) openPart({ map, room: room.room, part: zone.id });
  };
  const off = !room.drawn;

  return (
    <Tip tip={off ? "Move this place first" : null} wrap>
      {words === undefined ? (
        <GhostIconButton
          aria-label={`Outline ${zone?.label}`}
          disabled={off}
          onClick={start}
        >
          <Pentagon />
        </GhostIconButton>
      ) : (
        <Button
          size="sm"
          variant="secondary"
          className="h-6 px-2 text-xs"
          disabled={off}
          onClick={start}
        >
          <Pentagon /> {words}
        </Button>
      )}
    </Tip>
  );
}
