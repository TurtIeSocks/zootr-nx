import { commands, type DevRoom } from "@/bindings";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { openPart, useOutlines } from "@/features/map-view/rooms-data";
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
  const outlines = useOutlines(map);

  const label =
    outlines.status === "ok"
      ? outlines.data.shapes.find((s) => s.room === room.room && s.part === "a")
          ?.label
      : undefined;
  const moved = room.drawn ? undefined : "Move this place first";

  return (
    <li>
      <SaveField
        value=""
        label="Name of a new zone"
        placeholder={moved ?? "Add a zone by name"}
        verb="Add"
        off={!room.drawn || !label}
        save={async (name) => {
          const at: [number, number, number] = [
            label?.[0] ?? 0,
            label?.[1] ?? 0,
            label?.[2] ?? 0,
          ];
          const zone = await call(commands.devAddZone(room.leaf, name, at));
          openPart({ map, room: room.room, part: zone });
        }}
      />
    </li>
  );
}
