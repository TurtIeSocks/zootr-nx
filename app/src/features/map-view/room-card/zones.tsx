import { Trash2 } from "lucide-react";
import { commands, type DevRoom } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { CardFold } from "@/features/map-view/room-card/card-fold";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { OutlineButton } from "@/features/map-view/room-card/outline-button";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import {
  type ZoneOption,
  zonesOf,
} from "@/features/map-view/room-card/zones-of";
import { floorOf, openPart } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** The card's lists of a room's parts: the zones drawn by hand, then what
 * has no outline, by whether a clear of the map keeps it. */
const LISTS = {
  zones: {
    name: "Your zones",
    holds: (z: ZoneOption) => z.outline.length > 0,
  },
  places: {
    name: "Grottos and named places",
    holds: (z: ZoneOption) => z.outline.length === 0 && z.stays,
  },
  pieces: {
    name: "Derived pieces",
    holds: (z: ZoneOption) => z.outline.length === 0 && !z.stays,
  },
};

/** Props for {@link Zones}. */
interface ZonesProps {
  /** Which list. */
  of: keyof typeof LISTS;
  map: string;
  /** The room itself. */
  room: DevRoom;
  rooms: DevRoom[];
}

/** One list of a room's or an area's parts: each opens its card, is
 * outlined on the map, which makes it a zone, and goes on a delete, which
 * the writer refuses while a link names it. */
export function Zones({ of, map, room, rooms }: ZonesProps) {
  const itself = usePanel((s) => (floorOf(s) === null ? "area" : "room"));

  const { name, holds } = LISTS[of];
  const zones = zonesOf(rooms, room).filter((z) => z.id !== "a" && holds(z));

  return (
    <CardFold
      id={of}
      name={name}
      count={zones.length}
      none={
        of === "zones"
          ? `None yet. Checks you haven't drawn a zone around sit in the ${itself} itself.`
          : undefined
      }
    >
      {zones.map((z) => (
        <LitRow
          key={z.id}
          lit={`part:${room.room}:${z.id}`}
          className="flex items-center gap-1.5 text-xs"
        >
          <button
            type="button"
            className="text-left hover:underline"
            onClick={() => openPart({ map, room: room.room, part: z.id })}
          >
            {z.label}
          </button>
          <span className="ml-auto" />
          <OutlineButton map={map} room={room} zone={z} />
          <WriteButton
            icon
            aria-label={`Delete ${z.label}`}
            write={() => call(commands.devDeleteZone(room.leaf, z.id))}
          >
            <Trash2 />
          </WriteButton>
        </LitRow>
      ))}
    </CardFold>
  );
}
