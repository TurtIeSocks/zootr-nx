import type { DevRooms, RoomOutlines } from "@/bindings";
import { GameLinkCard } from "@/features/map-view/game-link-card";
import { HookCard } from "@/features/map-view/hook-card";
import { arrowAt } from "@/features/map-view/link-arrows";
import type { MapCardProps } from "@/features/map-view/map-card";
import {
  doorSaid,
  landmarkId,
  landmarkSaid,
  linkSaid,
  type Mark,
  markOf,
  type Said,
  switchAt,
  switchSaid,
} from "@/features/map-view/marks";
import { ObjectCard } from "@/features/map-view/object-card";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { SaidCard } from "@/features/map-view/said-card";
import { useAnchor } from "@/features/map-view/use-anchor";
import { ZoneCard } from "@/features/map-view/zone-card";

/** Props for {@link MarkCard}. */
interface MarkCardProps extends Omit<MapCardProps, "anchor"> {
  /** The hovered mark's key. */
  hash: string;
  /** The map's box, to find the mark in. */
  box: React.RefObject<HTMLElement | null>;
}

/** Each kind's card title. */
const TITLE = {
  landmark: "Landmark",
  door: "Door",
  switch: "Switch",
  link: "Link",
  "game-link": "Link",
  zone: "Floor zone",
  object: "Object",
  hook: "Hookshot target",
  sign: "Not mapped",
};

/** The card of a layer's mark (a landmark, a door, a switch, a link), beside
 * it, as a check's pin has: what it says in its blocks. Nothing for a
 * check's or a hint's hover. */
export function MarkCard({ hash, ...card }: MarkCardProps) {
  const mark = markOf(hash);

  if (!mark) return null;

  if (mark.kind === "game-link")
    return <GameLinkCard mark={mark} hash={hash} {...card} />;

  if (mark.kind === "zone")
    return <ZoneCard mark={mark} hash={hash} {...card} />;

  if (mark.kind === "object")
    return <ObjectCard mark={mark} hash={hash} {...card} />;

  if (mark.kind === "hook")
    return <HookCard mark={mark} hash={hash} {...card} />;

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
    rooms.status === "ok" ? rooms.data : { rooms: [], links: [] },
  );

  if (!said) return null;

  return (
    <SaidCard {...card} anchor={anchor} label={TITLE[mark.kind]} said={said} />
  );
}

/** What `mark`'s card says, or null while its data isn't read or it's
 * gone. */
function saidOf(
  mark: Mark,
  outlines: RoomOutlines | null,
  data: DevRooms,
): Said | null {
  if (mark.kind === "link") {
    const arrow = arrowAt(data.links, mark.id);
    return arrow ? linkSaid(arrow, data) : null;
  }
  if (mark.kind === "door") {
    const door = outlines?.doors.find((d) => d.id === mark.id);
    return door ? doorSaid(door, data) : null;
  }
  if (mark.kind === "switch") {
    const at = switchAt(data.rooms, Number(mark.id));
    return at ? switchSaid(at, data) : null;
  }
  const landmark = outlines?.landmarks.find((l) => landmarkId(l) === mark.id);
  return landmark ? landmarkSaid(landmark) : null;
}
