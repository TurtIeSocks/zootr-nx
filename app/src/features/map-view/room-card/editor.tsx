import type { DevRoom, LinkLine } from "@/bindings";
import { Entries } from "@/features/map-view/room-card/entries";
import { OutlineBar } from "@/features/map-view/room-card/outline-bar";
import { OutlineButton } from "@/features/map-view/room-card/outline-button";
import { PartLinks } from "@/features/map-view/room-card/part-links";
import { PicksBar } from "@/features/map-view/room-card/picks-bar";
import { ZoneBar } from "@/features/map-view/room-card/zone-bar";
import { Zones } from "@/features/map-view/room-card/zones";

/** Props for {@link Editor}. */
interface EditorProps {
  map: string;
  room: DevRoom;
  rooms: DevRoom[];
  links: LinkLine[];
}

/** A room, an area or a zone of a hand-owned place (map debug tools spec,
 * 4): the outline being drawn for it, the floor zones picked, then what
 * it holds, a section each. */
export function Editor({ map, room, rooms, links }: EditorProps) {
  const main = room.part === "a";
  const at = { map, room, rooms };

  return (
    <>
      <div className="my-2">
        {main ? (
          <OutlineButton map={map} room={room} words="Draw a zone" />
        ) : (
          <ZoneBar {...at} />
        )}
        <OutlineBar map={map} room={room} />
        <PicksBar map={map} room={room} />
      </div>
      {main && <Zones of="zones" {...at} />}
      <Entries
        {...at}
        checks={main ? "Checks in no zone" : "Checks"}
        links={<PartLinks {...at} links={links} />}
      />
      {main && <Zones of="places" {...at} />}
      {main && <Zones of="pieces" {...at} />}
    </>
  );
}
