import type { DevRoom, LinkLine } from "@/bindings";
import { Button } from "@/components/ui/button";
import { LinkEdit } from "@/features/map-view/room-card/link-edit";
import { RoomChecks } from "@/features/map-view/room-card/room-checks";
import { Section } from "@/features/map-view/room-card/section";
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
  room: DevRoom | undefined;
  links: LinkLine[];
}

/** A part of a place not moved: its ways in, each need saved over
 * derive's, its ways out, and its checks. Adding waits for the move. */
export function Today({ at, room, links }: TodayProps) {
  const into = linksInto(links, at);
  const out = linksOutOf(links, at);

  return (
    <>
      <Section
        name="Ways in"
        none={into.length ? undefined : "No link leads in."}
      >
        {into.map((l) => (
          <LinkEdit
            key={`${l.line.at.path}:${l.line.at.line}:${l.from_room}${l.from}:${l.line.needs}`}
            link={l}
          />
        ))}
      </Section>
      <Section
        name="Ways out"
        none={out.length ? undefined : "No link leads out."}
      >
        {out.map((l) => (
          <RuleLineView
            key={`${l.line.at.path}:${l.line.at.line}:${l.to}${l.to_part}`}
            line={{
              ...l.line,
              what: `to ${partName(l.to, l.to_part)} by ${l.via}`,
            }}
            disk
          />
        ))}
      </Section>
      <Section name="Checks here">
        <RoomChecks hashes={room?.checks ?? []} />
      </Section>
      <p className="mt-2 flex gap-1">
        <Button
          size="sm"
          variant="secondary"
          className="h-6 px-2 text-xs"
          disabled
        >
          Add a link
        </Button>
        <Button
          size="sm"
          variant="secondary"
          className="h-6 px-2 text-xs"
          disabled
        >
          Add a zone
        </Button>
        <span className="text-[11px] text-ink-faint">
          Move this place first
        </span>
      </p>
    </>
  );
}
