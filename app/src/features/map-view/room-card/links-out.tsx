import type { DevRoom, LinkLine } from "@/bindings";
import { AddLink } from "@/features/map-view/room-card/add-link";
import { LinkRow } from "@/features/map-view/room-card/link-row";
import { backOf, paired } from "@/features/map-view/room-card/links";
import { Section } from "@/features/map-view/room-card/section";
import { linksOutOf } from "@/features/map-view/rooms-data";

/** Props for {@link LinksOut}. */
interface LinksOutProps {
  map: string;
  room: DevRoom;
  rooms: DevRoom[];
  links: LinkLine[];
}

/** A moved place's links out of a part, each with C1's actions, a pair
 * shown once with "both ways" ticked, and a new one to add. */
export function LinksOut({ map, room, rooms, links }: LinksOutProps) {
  const out = linksOutOf(links, { map, ...room });

  return (
    <Section name="Links out" none={out.length ? undefined : "None."}>
      {out.map((l) => (
        <LinkRow
          key={`${l.to}:${l.to_part}:${l.via}`}
          map={map}
          rooms={rooms}
          link={l}
          place={room.place}
          both={paired(l, backOf(links, l))}
        />
      ))}
      <AddLink map={map} room={room} rooms={rooms} />
    </Section>
  );
}
