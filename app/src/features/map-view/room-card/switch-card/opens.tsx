import type { Chip, DevRooms } from "@/bindings";
import { InlineError } from "@/components/callout";
import { openPick } from "@/features/map-view/dev-picks";
import { doorLinks, doorSwitches } from "@/features/map-view/door-links";
import { doorName } from "@/features/map-view/marks";
import { CheckName } from "@/features/map-view/room-card/check-name";
import { GoTo } from "@/features/map-view/room-card/go-to";
import { Section } from "@/features/map-view/room-card/section";
import {
  openPart,
  partLabel,
  useOutlines,
} from "@/features/map-view/rooms-data";

/** Props for {@link Opens}. */
interface OpensProps {
  map: string;
  hash: number;
  data: DevRooms;
}

/** Whatever waits for a switch: the doors, then the links that are no
 * door's, the checks and the other switches whose rules name it, each
 * opening its card. It subscribes to the map's doors. */
export function Opens({ map, hash, data }: OpensProps) {
  const outlines = useOutlines(map);

  if (outlines.status !== "ok")
    return (
      <InlineError
        error={outlines.status === "error" ? outlines.error : undefined}
      />
    );

  const { rooms, links } = data;
  const named = ({ names }: { names: Chip[] }) =>
    names.some((c) => c.kind === "switch" && c.hash === hash);
  const doors = outlines.data.doors.filter((d) =>
    doorSwitches(d, links).includes(hash),
  );
  const through = doors.flatMap((d) => {
    const { there, back } = doorLinks(d, links);
    return [there, back];
  });
  const ways = links.filter((l) => named(l) && !through.includes(l));
  const checks = rooms.flatMap((r) => r.rules.filter(named));
  const switches = rooms.flatMap((r) => r.switches.filter(named));
  const none = [doors, ways, checks, switches].every((x) => x.length === 0);

  return (
    <>
      <Section name="Opens" none={none ? "No rule asks it." : undefined}>
        {doors.map((d) => (
          <li key={d.id} className="mt-1">
            <GoTo onOpen={() => openPick({ kind: "door", map, id: d.id })}>
              Door {doorName(d, rooms)}
            </GoTo>
          </li>
        ))}
        {ways.map((l) => (
          <li
            key={`${l.from_room}${l.from}:${l.to}${l.to_part}:${l.via}`}
            className="mt-1"
          >
            <GoTo
              onOpen={() => openPart({ map, room: l.from_room, part: l.from })}
            >
              {partLabel(rooms, l.from_room, l.from)} to{" "}
              {partLabel(rooms, l.to, l.to_part)} by {l.via}
            </GoTo>
          </li>
        ))}
        {checks.map((c) => (
          <li key={c.hash} className="mt-1">
            <CheckName hash={c.hash} />
          </li>
        ))}
        {switches.map((s) => (
          <li key={s.hash} className="mt-1">
            <GoTo
              onOpen={() => openPick({ kind: "switch", map, id: `${s.hash}` })}
            >
              Switch {s.name}
            </GoTo>
          </li>
        ))}
      </Section>
      {!outlines.data.switches.some((s) => s.hash === hash) && (
        <p className="mt-2 text-[11px] text-ink-faint">
          An event sets it, so it has no place on the map.
        </p>
      )}
    </>
  );
}
