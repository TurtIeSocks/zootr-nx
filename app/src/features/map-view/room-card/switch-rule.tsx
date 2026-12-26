import { commands, type DevRoom, type DevSwitch } from "@/bindings";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { ZoneSelect } from "@/features/map-view/room-card/zone-select";
import { zonesOf } from "@/features/map-view/room-card/zones-of";
import { call } from "@/lib/api";

/** Props for {@link SwitchRule}. */
interface SwitchRuleProps {
  sw: DevSwitch;
  /** The part it's set in. */
  room: DevRoom;
  rooms: DevRoom[];
  /** What heads it, beside its zone. */
  children: React.ReactNode;
}

/** A switch set in a part of a moved place: its zone and its rule. */
export function SwitchRule({ sw, room, rooms, children }: SwitchRuleProps) {
  const set = (needs: string, zone: string) =>
    call(commands.devSetSwitch(room.leaf, sw.hash, needs, zone));

  return (
    <LitRow lit={`switch:${sw.hash}`} className="mt-1.5">
      <div className="flex flex-wrap items-center gap-x-1.5 text-xs">
        {children}
        {sw.guess && (
          <Unreviewed
            entries={[{ kind: "switch", leaf: room.leaf, hash: sw.hash }]}
          />
        )}
        <span className="ml-auto">
          <ZoneSelect
            zones={zonesOf(rooms, room)}
            value={room.part}
            what={sw.name}
            move={(zone) => set(sw.needs, zone)}
          />
        </span>
      </div>
      {sw.why && <p className="text-ink-muted text-xs">{sw.why}</p>}
      <RuleForm
        place={room.place}
        needs={sw.needs}
        label={`Needs of ${sw.name}`}
        save={(needs) => set(needs, room.part)}
      />
    </LitRow>
  );
}
