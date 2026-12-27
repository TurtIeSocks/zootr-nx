import {
  commands,
  type DevBack,
  type DevRoom,
  type LinkLine,
  type RoomDoor,
} from "@/bindings";
import { Chips } from "@/features/map-view/room-card/chips";
import { atOf } from "@/features/map-view/room-card/links";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { call } from "@/lib/api";

/** Props for {@link LinkNeeds}. */
interface LinkNeedsProps {
  map: string;
  rooms: DevRoom[];
  place: string;
  link: LinkLine;
  /** The link in words, for the controls' labels. */
  what: string;
  /** Whether a change reaches the link back too. */
  back: DevBack;
  /** The door whose card it's in, where its two halves are named. */
  door?: RoomDoor;
}

/** A door's link stays the walk through it, whatever its rule names. Any
 * other's way is read from its rule. */
const keptWay = (link: LinkLine, door?: RoomDoor) =>
  door ? { via: link.via } : {};

/** What a link needs: its switches and small key as chips, each written as
 * it's added or taken off, and the rest of its rule with its note. */
export function LinkNeeds(props: LinkNeedsProps) {
  const { place, link, what, back, door } = props;
  const { chips, rest } = link.asks;

  return (
    <>
      <LinkChips {...props} />
      {door && <p className="mt-1.5 text-[11px] text-ink-faint">Also needs</p>}
      <RuleForm
        place={place}
        needs={rest}
        why={link.line.why}
        label={`Needs of the ${what}`}
        save={(rest, why) =>
          call(
            commands.devChangeLink(
              atOf(link),
              { needs: { chips, rest }, why, ...keptWay(link, door) },
              back,
            ),
          )
        }
      />
    </>
  );
}

/** A link's chips, which write as they change. */
function LinkChips({ map, rooms, link, what, back, door }: LinkNeedsProps) {
  const write = useWrite();

  const { chips, rest } = link.asks;

  return (
    <Chips
      map={map}
      rooms={rooms}
      chips={chips}
      what={what}
      lock={door?.lock}
      lead={door && "Opens with"}
      set={(chips) =>
        write(() =>
          call(
            commands.devChangeLink(
              atOf(link),
              { needs: { chips, rest }, ...keptWay(link, door) },
              back,
            ),
          ),
        )
      }
    />
  );
}
