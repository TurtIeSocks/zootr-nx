import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { usePanel } from "@/features/map-view/panel-store";
import { OutlineButton } from "@/features/map-view/room-card/outline-button";
import { titleOf } from "@/features/map-view/room-card/part-title";
import { zonesOf } from "@/features/map-view/room-card/zones-of";
import { openPart } from "@/features/map-view/rooms-data";

/** Props for {@link ZoneBar}. */
interface ZoneBarProps {
  map: string;
  /** The zone the card shows. */
  room: DevRoom;
  rooms: DevRoom[];
}

/** On a zone's own card, its outline to edit or to draw, and the way to
 * its room's or area's card. */
export function ZoneBar({ map, room, rooms }: ZoneBarProps) {
  const zone = zonesOf(rooms, room).find((z) => z.id === room.part);
  const home = rooms.find((r) => r.leaf === room.leaf && r.part === "a");

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <OutlineButton
        map={map}
        room={room}
        zone={zone}
        words={zone?.outline.length ? "Edit the outline" : "Draw its outline"}
      />
      {home && <Home map={map} home={home} />}
    </div>
  );
}

/** Opens the card of the room or area the zone is in, by its title, which
 * it subscribes to. */
function Home({ map, home }: { map: string; home: DevRoom }) {
  const title = usePanel((s) => titleOf(s, home));

  return (
    <GhostButton
      className="h-6 px-2 text-xs"
      onClick={() => openPart({ map, room: home.room, part: "a" })}
    >
      To {title}
    </GhostButton>
  );
}
