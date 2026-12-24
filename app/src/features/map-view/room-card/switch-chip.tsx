import type { DevRoom } from "@/bindings";
import { openPick } from "@/features/map-view/dev-picks";
import { switchAt } from "@/features/map-view/marks";
import { ChipTag } from "@/features/map-view/room-card/chip-tag";
import { partLabel } from "@/features/map-view/rooms-data";

/** Props for {@link SwitchChip}. */
interface SwitchChipProps {
  map: string;
  rooms: DevRoom[];
  hash: number;
  onDrop: () => void;
}

/** A switch a rule needs, with the room or zone it's in. A click goes to
 * the switch. */
export function SwitchChip({ map, rooms, hash, onDrop }: SwitchChipProps) {
  const at = switchAt(rooms, hash);

  return (
    <ChipTag
      kind="switch"
      onOpen={() => openPick({ kind: "switch", map, id: `${hash}` })}
      onDrop={onDrop}
    >
      {at
        ? `${at.sw.name} · ${partLabel(rooms, at.room.room, at.room.part)}`
        : `Switch ${hash.toString(16)}`}
    </ChipTag>
  );
}
