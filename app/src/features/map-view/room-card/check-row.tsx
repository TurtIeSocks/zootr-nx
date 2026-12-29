import { commands, type DevCheckRule, type DevRoom } from "@/bindings";
import { CheckName } from "@/features/map-view/room-card/check-name";
import { DropFetched } from "@/features/map-view/room-card/drop-fetched";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { ZoneSelect } from "@/features/map-view/room-card/zone-select";
import type { ZoneOption } from "@/features/map-view/room-card/zones-of";
import { call } from "@/lib/api";

/** Props for {@link CheckRow}. */
interface CheckRowProps {
  rule: DevCheckRule;
  /** The part it stands in. */
  room: DevRoom;
  zones: ZoneOption[];
}

/** A check in a moved place: its own rule over its kind's need, shown in
 * grey until one is typed, its note, and its zone, or a button to delete it
 * where it's only fetched from here. */
export function CheckRow({ rule, room, zones }: CheckRowProps) {
  const set = (needs: string, why: string, zone: string) =>
    call(
      commands.devSetCheck(
        room.leaf,
        rule.hash,
        room.part,
        needs || null,
        why || null,
        zone,
      ),
    );

  return (
    <LitRow lit={`check:${rule.hash}`} className="mt-1.5">
      <div className="flex flex-wrap items-center gap-x-1.5 text-xs">
        <CheckName hash={rule.hash} />
        {rule.guess && (
          <Unreviewed
            entries={[
              {
                kind: "check",
                leaf: room.leaf,
                hash: rule.hash,
                part: room.part,
              },
            ]}
          />
        )}
        <span className="ml-auto">
          {rule.fetched ? (
            <DropFetched hash={rule.hash} room={room} />
          ) : (
            <ZoneSelect
              zones={zones}
              value={room.part}
              what={`check ${rule.hash}`}
              move={(zone) => set(rule.needs, rule.why, zone)}
            />
          )}
        </span>
      </div>
      <RuleForm
        place={room.place}
        needs={rule.needs}
        why={rule.why}
        label={`Needs of check ${rule.hash}`}
        placeholder={rule.kind ?? "Its kind asks nothing"}
        empty
        noted
        save={(needs, why) => set(needs, why, room.part)}
      />
    </LitRow>
  );
}
