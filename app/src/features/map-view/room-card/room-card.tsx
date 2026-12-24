import { useEffect } from "react";
import { commands } from "@/bindings";
import { MapCard, type MapCardProps } from "@/features/map-view/map-card";
import { clearOutline } from "@/features/map-view/outline-draft";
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
interface RoomCardProps extends MapCardProps {
  at: RoomAt;
}

/** A room, an area or a zone in dev mode, beside its label: its name,
 * then in a moved place the editor (hand-owned places spec, C3), and in
 * any other the ways in with their needs to save over derive's, the ways
 * out and its checks. A check's logic is the way into its part and its
 * own needs, so a need set here reaches every check in it. Its writes'
 * failures show in it, and closing it drops an outline being drawn. */
export function RoomCard({ at, ...card }: RoomCardProps) {
  const rooms = useRooms(at.map);

  // The outline being drawn goes with the card.
  useEffect(() => clearOutline, []);

  if (rooms.status !== "ok") return null;

  const { links } = rooms.data;
  const room = rooms.data.rooms.find((r) => isPart(r, at));
  const named = room?.part_name ?? room?.name;
  const title = `Part ${partName(at.room, at.part)}${named ? ` · ${named}` : ""}`;
  const unreviewed = room
    ? [
        ...linksOutOf(links, at).map((l) => l.line),
        ...room.rules,
        ...room.switches,
      ].filter((e) => e.guess).length
    : 0;

  return (
    <MapCard
      {...card}
      label="Room detail"
      className="max-h-[36rem] w-[30rem] overflow-auto"
    >
      <RequestProvider inline>
        <CardHead
          heading={title}
          room={room}
          unreviewed={unreviewed}
          onClose={card.onClose}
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
              label="Name of this part"
              placeholder="Name this part"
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
            rooms={rooms.data.rooms}
            links={links}
          />
        ) : (
          <Today key={roomKey(at)} at={at} room={room} links={links} />
        )}
      </RequestProvider>
    </MapCard>
  );
}
