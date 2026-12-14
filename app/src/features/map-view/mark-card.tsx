import type { LinkLine, RoomOutlines } from "@/bindings";
import { MapCard, type MapCardProps } from "@/features/map-view/map-card";
import {
  doorSaid,
  landmarkId,
  landmarkSaid,
  linkSaid,
  type Mark,
  markOf,
  pairs,
  type Said,
} from "@/features/map-view/marks";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { useAnchor } from "@/features/map-view/use-anchor";

/** Props for {@link MarkCard}. */
interface MarkCardProps extends Omit<MapCardProps, "anchor"> {
  /** The hovered mark's key. */
  hash: string;
  /** The map's box, to find the mark in. */
  box: React.RefObject<HTMLElement | null>;
}

/** Each kind's card title. */
const TITLE = { landmark: "Landmark", door: "Small-key door", link: "Link" };

/** The card of a dev layer's mark (a landmark, a key door, a link), beside
 * it, as a check's pin has: what it says in its blocks. Nothing for a
 * check's or a stone's hover. */
export function MarkCard({ hash, ...card }: MarkCardProps) {
  const mark = markOf(hash);

  if (!mark) return null;

  return <CardOf mark={mark} hash={hash} {...card} />;
}

/** Props for {@link CardOf}. */
interface CardOfProps extends MarkCardProps {
  mark: Mark;
}

/** The card of `mark`, once its map's data is read. It subscribes to the
 * map's outlines and rooms. */
function CardOf({ mark, hash, box, ...card }: CardOfProps) {
  const anchor = useAnchor(box, hash);
  const outlines = useOutlines(mark.map);
  const rooms = useRooms(mark.map);

  const said = saidOf(
    mark,
    outlines.status === "ok" ? outlines.data : null,
    rooms.status === "ok" ? rooms.data.links : [],
  );

  if (!said) return null;

  return (
    <MapCard
      {...card}
      anchor={anchor}
      label={TITLE[mark.kind]}
      className="flex w-80 flex-col gap-2"
    >
      {said.map(([title, ...rest], i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a card's blocks keep their order
        <div key={i}>
          <p className="font-semibold">{title}</p>
          {rest.map((line, j) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: a block's lines keep their order
            <p key={j} className="text-ink-muted">
              {line}
            </p>
          ))}
        </div>
      ))}
    </MapCard>
  );
}

/** What `mark`'s card says, or null while its data isn't read or it's
 * gone. */
function saidOf(
  mark: Mark,
  outlines: RoomOutlines | null,
  links: LinkLine[],
): Said | null {
  if (mark.kind === "link") {
    const ways = pairs(links).find(([key]) => key === mark.id)?.[1];
    return ways ? linkSaid(ways) : null;
  }
  if (mark.kind === "door") {
    const door = outlines?.doors.find((d) => d.id === mark.id);
    return door ? doorSaid(door) : null;
  }
  const landmark = outlines?.landmarks.find((l) => landmarkId(l) === mark.id);
  return landmark ? landmarkSaid(landmark) : null;
}
