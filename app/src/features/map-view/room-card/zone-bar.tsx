import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { OutlineButton } from "@/features/map-view/room-card/outline-button";
import { partLabel, zonesOf } from "@/features/map-view/room-card/zones-of";
import { openPart } from "@/features/map-view/rooms-data";

/** Props for {@link ZoneBar}. */
interface ZoneBarProps {
  map: string;
  /** The zone the card shows. */
  room: DevRoom;
  rooms: DevRoom[];
}

/** On a zone's own card, its outline to edit or to draw, and the way to
 * its room's card. */
export function ZoneBar({ map, room, rooms }: ZoneBarProps) {
  const zone = zonesOf(rooms, room).find((z) => z.id === room.part);

  return (
    <div className="mt-2 flex flex-wrap gap-1.5">
      <OutlineButton
        map={map}
        room={room}
        zone={zone}
        words={zone?.outline.length ? "Edit the outline" : "Draw its outline"}
      />
      <GhostButton
        onClick={() => openPart({ map, room: room.room, part: "a" })}
      >
        To room {partLabel(rooms, room.room, "a")}
      </GhostButton>
    </div>
  );
}
