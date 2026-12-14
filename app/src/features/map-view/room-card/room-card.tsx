import { X } from "lucide-react";
import type { ReactNode } from "react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import { MapCard, type MapCardProps } from "@/features/map-view/map-card";
import { LinkEdit } from "@/features/map-view/room-card/link-edit";
import { RoomChecks } from "@/features/map-view/room-card/room-checks";
import { SaveField } from "@/features/map-view/room-card/save-field";
import {
  isPart,
  linksInto,
  linksOutOf,
  partName,
  type RoomAt,
  useRooms,
} from "@/features/map-view/rooms-data";
import { RuleLineView } from "@/features/map-view/rule-line-view";
import { call } from "@/lib/api";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link RoomCard}. */
interface RoomCardProps extends MapCardProps {
  at: RoomAt;
}

/** A part of a room in dev mode, beside its label (map rooms layer spec):
 * the ways into it, each need editable, the ways out, and its checks,
 * which it can select all at once. A check's logic is the way into its
 * part and its own needs, so a need set here reaches every check in it. */
export function RoomCard({ at, ...card }: RoomCardProps) {
  const rooms = useRooms(at.map);

  if (rooms.status !== "ok") return null;

  const { links } = rooms.data;
  const room = rooms.data.rooms.find((r) => isPart(r, at));
  const into = linksInto(links, at);
  const out = linksOutOf(links, at);
  const named = room?.part_name ?? room?.name;
  const title = `Part ${partName(at.room, at.part)}${named ? ` · ${named}` : ""}`;

  return (
    <MapCard
      {...card}
      label="Room detail"
      className="max-h-[32rem] w-[28rem] overflow-auto"
    >
      <RequestProvider>
        <header className="flex items-center gap-2">
          <h2 className="font-medium">{title}</h2>
          <Button
            size="icon-sm"
            variant="ghost"
            className="-my-1.5 -mr-1 ml-auto size-6"
            aria-label="Close room detail"
            onClick={card.onClose}
          >
            <X />
          </Button>
        </header>
        {room && (
          <>
            <p className="text-[11px] text-ink-faint">
              {room.leaf}
              {!room.live && " · its derived files don't drive logic"}
            </p>
            <SaveField
              key={room.part_name ?? ""}
              value={room.part_name ?? ""}
              label="Name of this part"
              placeholder="Name this part"
              save={(name) =>
                call(commands.devSetPartName(room.leaf, room.part, name))
              }
            />
          </>
        )}
        <Section name="Ways in">
          {into.map((l) => (
            <LinkEdit
              key={`${l.line.at.path}:${l.line.at.line}:${l.from_room}${l.from}:${l.line.needs}`}
              link={l}
            />
          ))}
          {into.length === 0 && <None>No link leads in.</None>}
        </Section>
        <Section name="Ways out">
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
          {out.length === 0 && <None>No link leads out.</None>}
        </Section>
        <Section name="Checks here">
          <RoomChecks hashes={room?.checks ?? []} />
        </Section>
      </RequestProvider>
    </MapCard>
  );
}

/** One of the card's lists, headed. */
function Section({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className="mt-2 border-line border-t pt-1.5">
      <h3 className="font-medium text-xs">{name}</h3>
      <ul>{children}</ul>
    </section>
  );
}

/** A list's word that it's empty. */
function None({ children }: { children: ReactNode }) {
  return <li className="mt-1 text-ink-faint text-xs">{children}</li>;
}
