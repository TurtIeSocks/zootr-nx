import { commands, type DevRoom, type DevSwitch } from "@/bindings";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { ZoneSelect } from "@/features/map-view/room-card/zone-select";
import type { ZoneOption } from "@/features/map-view/room-card/zones-of";
import { call } from "@/lib/api";

/** Props for {@link SwitchRow}. */
interface SwitchRowProps {
  sw: DevSwitch;
  /** The part it's set in. */
  room: DevRoom;
  zones: ZoneOption[];
}

/** A switch set in a part of a moved place: its rule and its zone. */
export function SwitchRow({ sw, room, zones }: SwitchRowProps) {
  const set = (needs: string, zone: string) =>
    call(commands.devSetSwitch(room.leaf, sw.hash, needs, zone));

  return (
    <li className="mt-1.5">
      <div className="flex flex-wrap items-center gap-x-1.5 text-xs">
        <span className="font-mono">{sw.name}</span>
        {sw.guess && (
          <Unreviewed
            entry={{ kind: "switch", leaf: room.leaf, hash: sw.hash }}
          />
        )}
        <span className="ml-auto">
          <ZoneSelect
            zones={zones}
            value={room.part}
            what={sw.name}
            move={(zone) => set(sw.needs, zone)}
          />
        </span>
      </div>
      {sw.why && <p className="text-ink-muted text-xs">{sw.why}</p>}
      <RuleForm
        key={sw.needs}
        place={room.place}
        needs={sw.needs}
        label={`Needs of ${sw.name}`}
        save={(needs) => set(needs, room.part)}
      />
    </li>
  );
}
