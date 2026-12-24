import {
  commands,
  type DevRoom,
  type LinkLine,
  type RoomDoor,
} from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { endOf } from "@/features/map-view/door-links";
import { LinkNeeds } from "@/features/map-view/room-card/link-needs";
import { atOf } from "@/features/map-view/room-card/links";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { partLabel } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link DoorRule}. */
interface DoorRuleProps {
  map: string;
  rooms: DevRoom[];
  door: RoomDoor;
  link: LinkLine;
  /** Which of the links it stands for aren't reviewed yet. */
  unreviewed: LinkLine[];
  /** The rule stands for both ways, for one of the two, or for the only
   * way there is. */
  reach: "both" | "one" | "only";
  /** Shows one rule for both ways, once they're the same. */
  onJoin: () => void;
  /** Shows a rule each way. */
  onSplit: () => void;
}

/** What a door needs, both ways or one. */
export function DoorRule({
  map,
  rooms,
  door,
  link,
  unreviewed,
  reach,
  onJoin,
  onSplit,
}: DoorRuleProps) {
  const at = atOf(link);
  const way = `From ${partLabel(rooms, link.from_room, link.from)}`;
  const place =
    endOf(rooms, { room: link.from_room, part: link.from })?.place ?? "";

  return (
    <section className="mt-2 border-line border-t pt-1.5">
      <div className="flex flex-wrap items-center gap-x-1.5 text-xs">
        <h3 className="font-medium">{reach === "both" ? "Both ways" : way}</h3>
        <span className="text-ink-faint">by {link.via}</span>
        {unreviewed.length > 0 && (
          <Unreviewed
            entries={unreviewed.map((l) => ({ kind: "link", at: atOf(l) }))}
          />
        )}
        {reach === "both" && (
          <GhostButton
            className="ml-auto h-6 px-1.5 text-[11px]"
            onClick={onSplit}
          >
            A rule each way
          </GhostButton>
        )}
        {reach === "one" && (
          <WriteButton
            className="ml-auto h-6 px-1.5 text-[11px]"
            aria-label={`Use the rule ${way.toLowerCase()} both ways`}
            write={async () => {
              await call(commands.devSetBoth(at, true));
              onJoin();
            }}
          >
            Use both ways
          </WriteButton>
        )}
      </div>
      <LinkNeeds
        map={map}
        rooms={rooms}
        place={place}
        link={link}
        what={
          reach === "both" ? "door" : `door from ${link.from_room}${link.from}`
        }
        back={reach === "both" ? "too" : "alone"}
        door={door}
      />
    </section>
  );
}
