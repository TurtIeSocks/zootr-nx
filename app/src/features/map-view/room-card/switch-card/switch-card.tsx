import { commands, type DevRooms } from "@/bindings";
import { switchAt } from "@/features/map-view/marks";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { GoTo } from "@/features/map-view/room-card/go-to";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { Section } from "@/features/map-view/room-card/section";
import { Opens } from "@/features/map-view/room-card/switch-card/opens";
import { SwitchRule } from "@/features/map-view/room-card/switch-rule";
import { openPart, partLabel } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link SwitchCard}. */
interface SwitchCardProps {
  map: string;
  /** Its flag's hash. */
  hash: number;
  data: DevRooms;
  onClose: () => void;
}

/** A switch (draw the logic spec, 7): its name, its zone and its own rule,
 * and what it opens. A rule keeps its hash, so a new name breaks none. */
export function SwitchCard({ map, hash, data, onClose }: SwitchCardProps) {
  const at = switchAt(data.rooms, hash);

  if (!at)
    return (
      <>
        <CardHead heading="Switch" onClose={onClose} />
        <p className="mt-1 text-ink-faint text-xs">
          Logic has no entry for this switch.
        </p>
      </>
    );

  const { sw, room } = at;

  return (
    <>
      <CardHead heading={`Switch · ${sw.name}`} onClose={onClose} />
      <CardError />
      <SaveField
        value={sw.name}
        label="Name of this switch"
        off={!room.drawn}
        save={(name) => call(commands.devNameSwitch(room.leaf, hash, name))}
      />
      <Section
        name="Set in"
        none={room.drawn ? undefined : "Move this place first to edit it."}
      >
        {room.drawn && (
          <SwitchRule sw={sw} room={room} rooms={data.rooms}>
            <GoTo
              onOpen={() => openPart({ map, room: room.room, part: room.part })}
            >
              {partLabel(data.rooms, room.room, room.part)}
            </GoTo>
          </SwitchRule>
        )}
      </Section>
      <Opens map={map} hash={hash} data={data} />
    </>
  );
}
