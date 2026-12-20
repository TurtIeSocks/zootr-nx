import { Trash2 } from "lucide-react";
import { commands, type DevRoom } from "@/bindings";
import { Tip } from "@/components/tip";
import { AddZone } from "@/features/map-view/room-card/add-zone";
import { Section } from "@/features/map-view/room-card/section";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { zonesOf } from "@/features/map-view/room-card/zones-of";
import { openPart } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link Zones}. */
interface ZonesProps {
  map: string;
  /** The room itself. */
  room: DevRoom;
  rooms: DevRoom[];
}

/** The zones of a room or an area: each opens its card, and goes on a
 * delete, which the writer refuses while a link names it. Then a new one
 * to add. */
export function Zones({ map, room, rooms }: ZonesProps) {
  const zones = zonesOf(rooms, room).filter((z) => z.id !== "a");

  return (
    <Section name="Zones" none={zones.length ? undefined : "None."}>
      {zones.map((z) => (
        <li key={z.id} className="mt-1 flex items-center gap-1.5 text-xs">
          <button
            type="button"
            className="hover:underline"
            onClick={() => openPart({ map, room: room.room, part: z.id })}
          >
            {z.label}
          </button>
          <Tip tip={room.drawn ? null : "Move this place first"} wrap>
            <WriteButton
              icon
              className="ml-auto"
              disabled={!room.drawn}
              aria-label={`Delete ${z.label}`}
              write={() => call(commands.devDeleteZone(room.leaf, z.id))}
            >
              <Trash2 />
            </WriteButton>
          </Tip>
        </li>
      ))}
      <AddZone map={map} room={room} />
    </Section>
  );
}
