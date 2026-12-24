import { commands, type DevRoom } from "@/bindings";
import { openPick } from "@/features/map-view/dev-picks";
import { CheckRow } from "@/features/map-view/room-card/check-row";
import { GoTo } from "@/features/map-view/room-card/go-to";
import { Section } from "@/features/map-view/room-card/section";
import { SelectAll } from "@/features/map-view/room-card/select-all";
import { SwitchRule } from "@/features/map-view/room-card/switch-rule";
import { ZoneSelect } from "@/features/map-view/room-card/zone-select";
import { zonesOf } from "@/features/map-view/room-card/zones-of";
import { call } from "@/lib/api";

/** Props for {@link Entries}. */
interface EntriesProps {
  map: string;
  room: DevRoom;
  rooms: DevRoom[];
}

/** A moved place's switches, exits and checks in a part, each to edit
 * and move between the room's zones. */
export function Entries({ map, room, rooms }: EntriesProps) {
  const zones = zonesOf(rooms, room);

  return (
    <>
      <Section
        name="Switches"
        none={room.switches.length ? undefined : "None."}
      >
        {room.switches.map((sw) => (
          <SwitchRule key={sw.hash} sw={sw} room={room} rooms={rooms}>
            <GoTo
              onOpen={() => openPick({ kind: "switch", map, id: `${sw.hash}` })}
            >
              {sw.name}
            </GoTo>
          </SwitchRule>
        ))}
      </Section>
      <Section name="Exits" none={room.exits.length ? undefined : "None."}>
        {room.exits.map((e) => (
          <li key={e.hash} className="mt-1 flex items-center gap-1.5 text-xs">
            {e.name}
            <span className="ml-auto">
              <ZoneSelect
                zones={zones}
                value={room.part}
                what={e.name}
                move={(zone) =>
                  call(commands.devSetExitZone(room.leaf, e.hash, zone))
                }
              />
            </span>
          </li>
        ))}
      </Section>
      <Section name="Checks" none={room.rules.length ? undefined : "None."}>
        {room.rules.map((r) => (
          <CheckRow key={r.hash} rule={r} room={room} zones={zones} />
        ))}
        {room.checks.length > 0 && <SelectAll hashes={room.checks} />}
      </Section>
    </>
  );
}
