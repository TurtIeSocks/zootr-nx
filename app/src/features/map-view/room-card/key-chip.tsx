import type { DevRoom } from "@/bindings";
import { openPick } from "@/features/map-view/dev-picks";
import { doorName } from "@/features/map-view/marks";
import { ChipTag } from "@/features/map-view/room-card/chip-tag";
import { useOutlines } from "@/features/map-view/rooms-data";

/** Props for {@link KeyChip}. */
interface KeyChipProps {
  map: string;
  rooms: DevRoom[];
  /** The small-key door it's spent on, as the rule names it. */
  door: string;
  /** The lock of the door whose card it's in: its own key says no more. */
  own?: string | null;
  onDrop: () => void;
}

/** A small key a rule needs, with the door it's spent on. A click goes to
 * that door. */
export function KeyChip({ map, rooms, door, own, onDrop }: KeyChipProps) {
  const outlines = useOutlines(map);

  const spent =
    outlines.status === "ok"
      ? outlines.data.doors.find((d) => d.lock === door)
      : undefined;

  return (
    <ChipTag
      kind="key"
      onOpen={
        spent && door !== own
          ? () => openPick({ kind: "door", map, id: spent.id })
          : undefined
      }
      onDrop={onDrop}
    >
      {spent && door !== own
        ? `Small key · ${doorName(spent, rooms)}`
        : "Small key"}
    </ChipTag>
  );
}
