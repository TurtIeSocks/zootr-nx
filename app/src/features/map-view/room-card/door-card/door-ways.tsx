import { useState } from "react";
import {
  commands,
  type DevRooms,
  type LinkLine,
  type RoomDoor,
} from "@/bindings";
import { doorLinks, endOf } from "@/features/map-view/door-links";
import { DoorRule } from "@/features/map-view/room-card/door-card/door-rule";
import { DoorSides } from "@/features/map-view/room-card/door-card/door-sides";
import { LinkRow } from "@/features/map-view/room-card/link-row";
import { atOf, backOf, paired } from "@/features/map-view/room-card/links";
import { Section } from "@/features/map-view/room-card/section";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { call } from "@/lib/api";

/** Props for {@link DoorWays}. */
interface DoorWaysProps {
  map: string;
  door: RoomDoor;
  data: DevRooms;
}

/** Why a door's links can't be edited, if they can't. */
function closed(door: RoomDoor, { rooms }: DevRooms) {
  const [a, b] = door.sides ?? [];
  if (!a || !b) return "It leads off the map, so it's an exit of its room.";
  if (a.room === b.room && a.part === b.part)
    return "Both its sides stand in one room: draw a zone behind it to put a rule on it.";
  if (!endOf(rooms, a)?.drawn) return "Move this place first to edit it.";
}

/** `links` less each that makes a pair with one before it. */
const pairedOnce = (links: LinkLine[]) =>
  links.filter((l, i) => {
    const back = backOf(links, l);
    return !(back && paired(l, back) && links.indexOf(back) < i);
  });

/** A door's own links, one rule for both ways or one each, whether each way
 * is on, and what else joins its rooms or asks its key. */
export function DoorWays({ map, door, data }: DoorWaysProps) {
  const { rooms, links } = data;
  const { there, back, others } = doorLinks(door, links);
  const own = [there, back].filter((l) => l !== undefined);
  const apart = own.length > 1 && there?.line.needs !== back?.line.needs;

  // Kept once open: a way edited until it reads as the other stays apart.
  const [split, setSplit] = useState(apart);

  const rules = split || apart ? own : own.slice(0, 1);
  const why = closed(door, data);
  const from = endOf(rooms, door.sides?.[0]);
  const place = from?.place ?? "";

  return (
    <>
      {why && <p className="mt-2 text-ink-faint text-xs">{why}</p>}
      {!why && own.length === 0 && (
        <div className="mt-2 flex items-center gap-2 text-xs">
          Not linked
          <WriteButton
            className="h-6 border border-line px-2 text-xs"
            write={async () => {
              const [a, b] = door.sides ?? [];
              if (!from || !a || !b) return;
              await call(
                commands.devAddLink(
                  {
                    leaf: from.leaf,
                    from: a.part,
                    to: b.room,
                    to_part: b.part,
                    via: "door",
                  },
                  {
                    chips: door.lock ? [{ kind: "key", door: door.lock }] : [],
                    rest: "always",
                  },
                  "",
                  true,
                ),
              );
            }}
          >
            Link its two sides
          </WriteButton>
        </div>
      )}
      {!why &&
        rules.map((l) => (
          <DoorRule
            key={`${l.from_room}${l.from}`}
            map={map}
            rooms={rooms}
            door={door}
            link={l}
            unreviewed={(rules.length === 1 ? own : [l]).filter(
              (o) => o.line.guess,
            )}
            reach={
              own.length === 1 ? "only" : rules.length === 1 ? "both" : "one"
            }
            onJoin={() => setSplit(false)}
            onSplit={() => setSplit(true)}
          />
        ))}
      {!why && own.length > 0 && (
        <DoorSides door={door} rooms={rooms} there={there} back={back} />
      )}
      {others.length > 0 && (
        <Section name="Other links between them">
          {pairedOnce(others).map((l) => (
            <LinkRow
              key={Object.values(atOf(l)).join(":")}
              map={map}
              rooms={rooms}
              link={l}
              place={place}
              both={paired(l, backOf(links, l))}
              between
            />
          ))}
        </Section>
      )}
    </>
  );
}
