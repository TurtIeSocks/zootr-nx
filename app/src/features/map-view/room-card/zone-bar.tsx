import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { usePanel } from "@/features/map-view/panel-store";
import { titleOf } from "@/features/map-view/part-title";
import { OutlineButton } from "@/features/map-view/room-card/outline-button";
import { SplitButton } from "@/features/map-view/room-card/split-button";
import { ZoneAges } from "@/features/map-view/room-card/zone-ages";
import {
  type ZoneOption,
  zonesOf,
} from "@/features/map-view/room-card/zones-of";
import { floorOf, openPart } from "@/features/map-view/rooms-data";
import { ALT, MOD } from "@/lib/platform";

/** Props for {@link ZoneBar}. */
interface ZoneBarProps {
  map: string;
  /** The zone the card shows. */
  room: DevRoom;
  rooms: DevRoom[];
}

/** On a zone's own card, its outline to change, to draw or to split, the way to its
 * room's or area's card, and whether it's of both ages. */
export function ZoneBar({ map, room, rooms }: ZoneBarProps) {
  const zone = zonesOf(rooms, room).find((z) => z.id === room.part);
  const home = rooms.find((r) => r.leaf === room.leaf && r.part === "a");

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {zone && <OwnOutline map={map} room={room} zone={zone} />}
      {zone && zone.outline.length > 0 && <SplitButton map={map} room={room} />}
      {home && <Home map={map} home={home} />}
      <ZoneAges room={room} />
    </div>
  );
}

/** Props for {@link OwnOutline}. */
interface OwnOutlineProps {
  map: string;
  room: DevRoom;
  zone: ZoneOption;
}

/** How to change the zone's outline on the map, or the way to its floor, or
 * to draw it. Subscribes to the floor shown. */
function OwnOutline({ map, room, zone }: OwnOutlineProps) {
  const floor = usePanel(floorOf);

  const drawn = zone.outline.length > 0;

  if (drawn && (floor === null || zone.floor === floor))
    return (
      <p className="order-last w-full text-[11px] text-ink-faint">
        On the map, drag a corner to move it, or a dot between two to add one.
        Right-click deletes a corner, Delete the zone, and {MOD}Z undoes. Hold{" "}
        {ALT} as you drag to stop it snapping, or to pull it off a zone that
        shares it. Shift-click two or more zones to join them.
      </p>
    );

  return (
    <OutlineButton
      map={map}
      room={room}
      zone={zone}
      words={drawn ? `Go to ${zone.floor}` : "Draw its outline"}
    />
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
