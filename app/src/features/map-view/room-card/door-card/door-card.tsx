import type { DevRooms } from "@/bindings";
import { InlineError } from "@/components/callout";
import { holdOf } from "@/features/map-view/door-links";
import { counted, DOOR_TITLE, doorName } from "@/features/map-view/marks";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { DoorWays } from "@/features/map-view/room-card/door-card/door-ways";
import { useOutlines } from "@/features/map-view/rooms-data";

/** Props for {@link DoorCard}. */
interface DoorCardProps {
  map: string;
  /** Its placement. */
  id: string;
  data: DevRooms;
  onClose: () => void;
}

/** A door between two rooms (draw the logic spec, 6): what holds it shut,
 * the keys the key calculator asks past it, and its links to edit. It has
 * no entry of its own: its rule is the link's between what its two sides
 * stand in, the zone there or else the room. */
export function DoorCard({ map, id, data, onClose }: DoorCardProps) {
  const outlines = useOutlines(map);

  const door =
    outlines.status === "ok"
      ? outlines.data.doors.find((d) => d.id === id)
      : undefined;

  if (!door)
    return (
      <>
        <CardHead heading="Door" onClose={onClose} />
        <InlineError
          error={outlines.status === "error" ? outlines.error : undefined}
        />
      </>
    );

  return (
    <>
      <CardHead
        heading={`Door · ${doorName(door, data.rooms)}`}
        onClose={onClose}
      />
      <CardError />
      <p className="text-[11px] text-ink-faint">
        {[
          DOOR_TITLE[holdOf(door, data.links)],
          ...(door.boss ? ["logic asks its key by itself"] : []),
          ...door.into.map(
            (s) =>
              `${s.keys.length ? `${counted(s.keys)} keys` : "no key"} asked into ${s.part}`,
          ),
        ].join(" · ")}
      </p>
      <DoorWays map={map} door={door} data={data} />
    </>
  );
}
