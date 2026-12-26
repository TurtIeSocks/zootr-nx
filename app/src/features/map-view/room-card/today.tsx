import type { DevRoom, LinkLine } from "@/bindings";
import { CardFold } from "@/features/map-view/room-card/card-fold";
import { LinkEdit } from "@/features/map-view/room-card/link-edit";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { OutlineButton } from "@/features/map-view/room-card/outline-button";
import { RoomChecks } from "@/features/map-view/room-card/room-checks";
import {
  linksInto,
  linksOutOf,
  partName,
  type RoomAt,
} from "@/features/map-view/rooms-data";
import { RuleLineView } from "@/features/map-view/rule-line-view";

/** Props for {@link Today}. */
interface TodayProps {
  at: RoomAt;
  room: DevRoom;
  links: LinkLine[];
}

/** A part of a place not hand-owned: its checks, then its ways in, each
 * need saved over derive's, and its ways out. Drawing waits for the
 * move. */
export function Today({ at, room, links }: TodayProps) {
  const into = linksInto(links, at);
  const out = linksOutOf(links, at);

  return (
    <>
      <div className="my-2">
        <OutlineButton map={at.map} room={room} words="Draw a zone" />
        <p className="mt-1 text-[11px] text-ink-faint">Move this place first</p>
      </div>
      <CardFold id="checks" name="Checks" count={room.checks.length}>
        <RoomChecks hashes={room.checks} />
      </CardFold>
      <CardFold id="links" name="Links" count={into.length + out.length}>
        {into.map((l) => (
          <LitRow
            key={`${l.leaf}:${l.from_room}${l.from}:${l.via}`}
            lit={`part:${l.from_room}:${l.from}`}
          >
            <ul>
              <LinkEdit link={l} />
            </ul>
          </LitRow>
        ))}
        {out.map((l) => (
          <LitRow
            key={`${l.line.at.path}:${l.line.at.line}:${l.to}${l.to_part}`}
            lit={`part:${l.to}:${l.to_part}`}
          >
            <ul>
              <RuleLineView
                line={{
                  ...l.line,
                  what: `to ${partName(l.to, l.to_part)} by ${l.via}`,
                }}
                disk
              />
            </ul>
          </LitRow>
        ))}
      </CardFold>
    </>
  );
}
