import type { ReactNode } from "react";
import { commands, type DevRoom } from "@/bindings";
import { openPick } from "@/features/map-view/dev-picks";
import { CardFold } from "@/features/map-view/room-card/card-fold";
import { CheckRow } from "@/features/map-view/room-card/check-row";
import { GoTo } from "@/features/map-view/room-card/go-to";
import { LitRow } from "@/features/map-view/room-card/lit-row";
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
  /** What the list of checks is called. */
  checks: string;
  /** The part's links, which stand before its exits. */
  links: ReactNode;
}

/** A hand-owned place's checks, switches and exits in a part, each to edit
 * and move between the room's zones, with the part's links among them. */
export function Entries({ map, room, rooms, checks, links }: EntriesProps) {
  const zones = zonesOf(rooms, room);

  return (
    <>
      <CardFold id="checks" name={checks} count={room.rules.length}>
        {room.rules.map((r) => (
          <CheckRow key={r.hash} rule={r} room={room} zones={zones} />
        ))}
        <SelectAll hashes={room.checks} />
      </CardFold>
      <CardFold id="switches" name="Switches" count={room.switches.length}>
        {room.switches.map((sw) => (
          <SwitchRule key={sw.hash} sw={sw} room={room} rooms={rooms}>
            <GoTo
              onOpen={() => openPick({ kind: "switch", map, id: `${sw.hash}` })}
            >
              {sw.name}
            </GoTo>
          </SwitchRule>
        ))}
      </CardFold>
      {links}
      <CardFold id="exits" name="Exits" count={room.exits.length}>
        {room.exits.map((e) => (
          <LitRow
            key={e.hash}
            lit={`exit:${e.hash}`}
            className="mt-1 flex items-center gap-1.5 text-xs"
          >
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
          </LitRow>
        ))}
      </CardFold>
    </>
  );
}
