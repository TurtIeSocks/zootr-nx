import type { DevRoom, LinkLine } from "@/bindings";
import { AddLink } from "@/features/map-view/room-card/add-link";
import { CardFold } from "@/features/map-view/room-card/card-fold";
import { LinkRow } from "@/features/map-view/room-card/link-row";
import { backOf, paired } from "@/features/map-view/room-card/links";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import {
  linksInto,
  linksOutOf,
  openPart,
  partLabel,
} from "@/features/map-view/rooms-data";

/** Props for {@link PartLinks}. */
interface PartLinksProps {
  map: string;
  room: DevRoom;
  rooms: DevRoom[];
  links: LinkLine[];
}

/** A hand-owned place's links at a part. Those out come first, each with
 * C1's actions, a pair shown once with "both ways" ticked. Those in are
 * read only: each opens the part it leaves from, where it's edited. Then a
 * new one to add, which with no links stands without the section. */
export function PartLinks({ map, room, rooms, links }: PartLinksProps) {
  const at = { map, ...room };
  const out = linksOutOf(links, at);
  const into = linksInto(links, at).filter((l) => !paired(l, backOf(links, l)));
  const count = out.length + into.length;
  const add = <AddLink map={map} room={room} rooms={rooms} />;

  if (count === 0) return <ul className="mb-2">{add}</ul>;

  return (
    <CardFold id="links" name="Links" count={count}>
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
      {into.map((l) => (
        <LitRow
          key={`from:${l.from_room}:${l.from}:${l.via}`}
          lit={`part:${l.from_room}:${l.from}`}
          className="mt-1 flex flex-wrap items-baseline gap-x-1.5 text-xs"
        >
          <button
            type="button"
            className="text-left hover:underline"
            onClick={() => openPart({ map, room: l.from_room, part: l.from })}
          >
            from {partLabel(rooms, l.from_room, l.from)}
          </button>
          <span className="text-ink-faint">by {l.via}</span>
          <span className="font-mono text-[12px]">{l.line.needs}</span>
          {l.off && <span className="text-[11px] text-danger-ink">off</span>}
          {l.line.guess && <Unreviewed />}
        </LitRow>
      ))}
      {add}
    </CardFold>
  );
}
