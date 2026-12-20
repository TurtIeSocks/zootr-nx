import type { DevRoom, LinkLine } from "@/bindings";
import { Entries } from "@/features/map-view/room-card/entries";
import { LinksIn } from "@/features/map-view/room-card/links-in";
import { LinksOut } from "@/features/map-view/room-card/links-out";
import { OutlineBar } from "@/features/map-view/room-card/outline-bar";
import { Zones } from "@/features/map-view/room-card/zones";

/** Props for {@link Editor}. */
interface EditorProps {
  map: string;
  room: DevRoom;
  rooms: DevRoom[];
  links: LinkLine[];
}

/** A room, an area or a zone of a moved place (hand-owned places spec,
 * C3): the outline being drawn for it, its zones, its links out and in,
 * and its switches, exits and checks. */
export function Editor({ map, room, rooms, links }: EditorProps) {
  return (
    <>
      <OutlineBar map={map} room={room} />
      {room.part === "a" && <Zones map={map} room={room} rooms={rooms} />}
      <LinksOut map={map} room={room} rooms={rooms} links={links} />
      <LinksIn map={map} room={room} rooms={rooms} links={links} />
      <Entries room={room} rooms={rooms} />
    </>
  );
}
