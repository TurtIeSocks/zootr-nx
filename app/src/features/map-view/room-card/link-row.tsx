import type { DevRoom, LinkLine } from "@/bindings";
import { LinkNeeds } from "@/features/map-view/room-card/link-needs";
import { LinkTools } from "@/features/map-view/room-card/link-tools";
import { atOf } from "@/features/map-view/room-card/links";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { openPart, partLabel } from "@/features/map-view/rooms-data";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** Props for {@link LinkRow}. */
interface LinkRowProps {
  map: string;
  rooms: DevRoom[];
  link: LinkLine;
  place: string;
  /** Its link back makes a pair with it. */
  both: boolean;
  /** Named from where it leaves too: in a card that's not that part's. */
  between?: boolean;
}

/** The link just added is in view. */
const seen = () => useShell.setPath("pages.linked", undefined);

/** A link out of a part in a moved place: its rule and note, its way,
 * whether it's on or goes both ways, and its delete. */
export function LinkRow({
  map,
  rooms,
  link,
  place,
  both,
  between = false,
}: LinkRowProps) {
  const key = `${link.to}:${link.to_part}:${link.via}`;

  const added = useShell((s) => s.pages?.linked === key);

  const at = atOf(link);
  const to = partLabel(rooms, link.to, link.to_part);
  const from = between ? partLabel(rooms, link.from_room, link.from) : "";
  const what = `link ${from && `from ${from} `}to ${to} by ${link.via}`;

  return (
    <LitRow
      lit={`part:${link.to}:${link.to_part}`}
      show={added}
      onShown={seen}
      className={cn("mt-1.5", link.off && "opacity-60")}
    >
      <div className="flex flex-wrap items-center gap-x-1.5 text-xs">
        <button
          type="button"
          className="text-left hover:underline"
          onClick={() => openPart({ map, room: link.to, part: link.to_part })}
        >
          {from && `${from} `}to {to}
        </button>
        <span className="text-ink-faint">by {link.via}</span>
        {both && <span className="text-[11px] text-ink-faint">both ways</span>}
        {link.off && <span className="text-[11px] text-danger-ink">off</span>}
        {link.line.guess && <Unreviewed entries={[{ kind: "link", at }]} />}
      </div>
      <LinkNeeds
        map={map}
        rooms={rooms}
        place={place}
        link={link}
        what={what}
        back="paired"
      />
      <LinkTools link={link} both={both} what={what} />
    </LitRow>
  );
}
