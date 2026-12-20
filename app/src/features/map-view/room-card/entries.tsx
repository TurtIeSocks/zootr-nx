import { commands, type DevRoom } from "@/bindings";
import { CheckRow } from "@/features/map-view/room-card/check-row";
import { Section } from "@/features/map-view/room-card/section";
import { SelectAll } from "@/features/map-view/room-card/select-all";
import { SwitchRow } from "@/features/map-view/room-card/switch-row";
import { ZoneSelect } from "@/features/map-view/room-card/zone-select";
import { zonesOf } from "@/features/map-view/room-card/zones-of";
import { call } from "@/lib/api";

/** Props for {@link Entries}. */
interface EntriesProps {
  room: DevRoom;
  rooms: DevRoom[];
}

/** A moved place's switches, exits and checks in a part, each to edit
 * and move between the room's zones. */
export function Entries({ room, rooms }: EntriesProps) {
  const zones = zonesOf(rooms, room);

  return (
    <>
      <Section
        name="Switches"
        none={room.switches.length ? undefined : "None."}
      >
        {room.switches.map((sw) => (
          <SwitchRow key={sw.hash} sw={sw} room={room} zones={zones} />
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
