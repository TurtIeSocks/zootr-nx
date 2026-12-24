import { useEffect } from "react";
import { commands, type DevRooms } from "@/bindings";
import { InlineError } from "@/components/callout";
import { dropWithCard } from "@/features/map-view/outline-draft";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { Editor } from "@/features/map-view/room-card/editor";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { Today } from "@/features/map-view/room-card/today";
import {
  isPart,
  linksOutOf,
  partName,
  type RoomAt,
  roomKey,
  useRooms,
} from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link RoomCard}. */
interface RoomCardProps {
  at: RoomAt;
  onClose: () => void;
}

/** A room, an area or a zone in dev mode, docked beside the map (draw the
 * logic spec, 2): its name, then in a moved place the editor (hand-owned
 * places spec, C3), and in any other the ways in with their needs to save
 * over derive's, the ways out and its checks. A check's logic is the way
 * into its part and its own needs, so a need set here reaches every check
 * in it. Its writes' failures show in it, as does a map's logic that
 * can't be read, and closing it drops an outline being drawn and the floor
 * zones picked. */
export function RoomCard({ at, onClose }: RoomCardProps) {
  const rooms = useRooms(at.map);

  useEffect(() => dropWithCard, []);

  return (
    <section
      aria-label="Room detail"
      className="min-h-0 w-[28rem] max-w-[60%] shrink-0 overflow-auto border-line border-l p-3 text-[13px]"
    >
      <RequestProvider inline>
        {rooms.status === "ok" ? (
          <Loaded at={at} data={rooms.data} onClose={onClose} />
        ) : (
          <>
            <CardHead heading={titleOf(at)} onClose={onClose} />
            <InlineError
              error={rooms.status === "error" ? rooms.error : undefined}
            />
          </>
        )}
      </RequestProvider>
    </section>
  );
}

/** What a part is called: the room itself, or a zone of it. */
const kindOf = (at: RoomAt) => (at.part === "a" ? "room" : "zone");

/** The card's title: the part's number, and its name if it has one. */
const titleOf = (at: RoomAt, named?: string | null) =>
  `${kindOf(at) === "room" ? "Room" : "Zone"} ${partName(at.room, at.part)}${named ? ` · ${named}` : ""}`;

/** Props for {@link Loaded}. */
interface LoadedProps extends RoomCardProps {
  data: DevRooms;
}

/** The card once its map's rooms are read. */
function Loaded({ at, data, onClose }: LoadedProps) {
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
