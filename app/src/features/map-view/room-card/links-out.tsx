import type { DevRoom, LinkLine } from "@/bindings";
import { AddLink } from "@/features/map-view/room-card/add-link";
import { LinkRow } from "@/features/map-view/room-card/link-row";
import { backOf, paired } from "@/features/map-view/room-card/links";
import { Section } from "@/features/map-view/room-card/section";
import { partLabel } from "@/features/map-view/room-card/zones-of";
import { linksOutOf, openPart } from "@/features/map-view/rooms-data";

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
          link={l}
          place={room.place}
          to={partLabel(rooms, l.to, l.to_part)}
          both={paired(l, backOf(links, l))}
          onOpen={() => openPart({ map, room: l.to, part: l.to_part })}
        />
      ))}
      <AddLink room={room} rooms={rooms} />
    </Section>
  );
}
