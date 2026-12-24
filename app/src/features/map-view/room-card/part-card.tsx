import { commands, type DevRooms } from "@/bindings";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { Editor } from "@/features/map-view/room-card/editor";
import { kindOf, titleOf } from "@/features/map-view/room-card/part-title";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { Today } from "@/features/map-view/room-card/today";
import {
  isPart,
  linksOutOf,
  type RoomAt,
  roomKey,
} from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link PartCard}. */
interface PartCardProps {
  at: RoomAt;
  data: DevRooms;
  onClose: () => void;
}

/** A room, an area or a zone: its name, then in a moved place the editor
 * (hand-owned places spec, C3), and in any other the ways in with their
 * needs to save over derive's, the ways out and its checks. A check's
 * logic is the way into its part and its own needs, so a need set here
 * reaches every check in it. */
export function PartCard({ at, data, onClose }: PartCardProps) {
  const { rooms, links } = data;
  const room = rooms.find((r) => isPart(r, at));
  const unreviewed = room
    ? [
        ...linksOutOf(links, at).map((l) => l.line),
        ...room.rules,
        ...room.switches,
      ].filter((e) => e.guess).length
    : 0;

  return (
    <>
      <CardHead
        heading={titleOf(at, room?.part_name ?? room?.name)}
        room={room}
        unreviewed={unreviewed}
        onClose={onClose}
      />
      <CardError />
      {room && (
        <>
          <p className="text-[11px] text-ink-faint">
            {room.leaf}
            {!room.live && " · its derived files don't drive logic"}
            {room.drawn && " · moved"}
          </p>
          <SaveField
            key={roomKey(at)}
            value={room.part_name ?? ""}
            label={`Name of this ${kindOf(at)}`}
            placeholder={`Name this ${kindOf(at)}`}
            save={(name) =>
              call(commands.devSetPartName(room.leaf, room.part, name))
            }
          />
        </>
      )}
      {room?.drawn ? (
        <Editor
          key={roomKey(at)}
          map={at.map}
          room={room}
          rooms={rooms}
          links={links}
        />
      ) : (
        <Today key={roomKey(at)} at={at} room={room} links={links} />
      )}
    </>
  );
}
