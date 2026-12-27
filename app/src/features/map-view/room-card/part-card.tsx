import { commands, type DevRoom, type DevRooms } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { Editor } from "@/features/map-view/room-card/editor";
import {
  kindOf,
  numberOf,
  titleOf,
} from "@/features/map-view/room-card/part-title";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { Today } from "@/features/map-view/room-card/today";
import {
  floorOf,
  isPart,
  linksOutOf,
  type RoomAt,
  roomKey,
} from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { useShell } from "@/stores/shell";

/** Props for {@link PartCard}. */
interface PartCardProps {
  at: RoomAt;
  data: DevRooms;
  onClose: () => void;
}

/** A room, an area or a zone: its name, then in a hand-owned place the
 * editor (map debug tools spec, 4), and in any other the ways in with
 * their needs to save over derive's, the ways out and its checks. A
 * check's logic is the way into its part and its own needs, so a need set
 * here reaches every check in it. Only its number where the map has no
 * such part. */
export function PartCard({ at, data, onClose }: PartCardProps) {
  const { rooms, links } = data;
  const room = rooms.find((r) => isPart(r, at));

  if (!room) return <CardHead heading={numberOf(at)} onClose={onClose} />;

  const unreviewed = [
    ...linksOutOf(links, at).map((l) => l.line),
    ...room.rules,
    ...room.switches,
  ].filter((e) => e.guess).length;

  return (
    <>
      <PartHead room={room} unreviewed={unreviewed} onClose={onClose} />
      <CardError />
      {!room.live && (
        <p className="text-[11px] text-ink-faint">
          Its derived files don't drive logic
        </p>
      )}
      <PartName key={`name:${roomKey(at)}`} at={at} room={room} />
      {room.drawn ? (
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

/** Its name box has the cursor. */
const named = () => useShell.setPath("pages.naming", undefined);

/** The part's name, to change. An area's own part is the area, which has
 * its name. A zone just drawn is ready for one. Subscribes to whether it's
 * that, and whether the map shown is an area's. */
function PartName({ at, room }: { at: RoomAt; room: DevRoom }) {
  const naming = useShell((s) => s.pages?.naming === roomKey(at));

  const itself = usePanel((s) => room.part === "a" && floorOf(s) === null);

  if (itself) return null;

  const kind = kindOf(room);

  return (
    <SaveField
      value={room.part_name ?? ""}
      label={`Name of this ${kind}`}
      placeholder={`Name this ${kind}`}
      ready={naming}
      onReady={named}
      save={(name) => call(commands.devSetPartName(room.leaf, room.part, name))}
    />
  );
}

/** Props for {@link PartHead}. */
interface PartHeadProps {
  room: DevRoom;
  unreviewed: number;
  onClose: () => void;
}

/** The card's head, titled as the map shown makes it, which it subscribes
 * to. */
function PartHead(props: PartHeadProps) {
  const heading = usePanel((s) => titleOf(s, props.room));

  return <CardHead heading={heading} {...props} />;
}
