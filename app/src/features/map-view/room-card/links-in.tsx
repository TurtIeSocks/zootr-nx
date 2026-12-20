import type { DevRoom, LinkLine } from "@/bindings";
import { backOf, paired } from "@/features/map-view/room-card/links";
import { Section } from "@/features/map-view/room-card/section";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { partLabel } from "@/features/map-view/room-card/zones-of";
import { linksInto, openPart } from "@/features/map-view/rooms-data";

/** Props for {@link LinksIn}. */
interface LinksInProps {
  map: string;
  room: DevRoom;
  rooms: DevRoom[];
  links: LinkLine[];
}

/** The links into a part, read only: each opens the part it leaves from,
 * where it's edited. One that makes a pair with a link out is that
 * link's, shown there. */
export function LinksIn({ map, room, rooms, links }: LinksInProps) {
  const all = linksInto(links, { map, ...room });
  const into = all.filter((l) => !paired(l, backOf(links, l)));
  const none = all.length ? "Only the pairs above." : "None.";

  return (
    <Section name="Links in" none={into.length ? undefined : none}>
      {into.map((l) => (
        <li
          key={`${l.from_room}:${l.from}:${l.via}`}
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
        </li>
      ))}
    </Section>
  );
}
