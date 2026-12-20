import { commands, type DevRoom } from "@/bindings";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { useRoomLabel } from "@/features/map-view/room-card/use-room-label";
import { openPart } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link AddZone}. */
interface AddZoneProps {
  map: string;
  /** The room itself. */
  room: DevRoom;
}

/** A new zone of a room by name, standing where the room's label does
 * until it's outlined, whose card opens once it's added. */
export function AddZone({ map, room }: AddZoneProps) {
  const at = useRoomLabel(map, room);

  const moved = room.drawn ? undefined : "Move this place first";

  return (
    <li>
      <SaveField
        value=""
        label="Name of a new zone"
        placeholder={moved ?? "Add a zone by name"}
        verb="Add"
        off={!room.drawn || !at}
        save={async (name) => {
          if (!at) return;
          const zone = await call(commands.devAddZone(room.leaf, name, at));
          openPart({ map, room: room.room, part: zone });
        }}
      />
    </li>
  );
}
