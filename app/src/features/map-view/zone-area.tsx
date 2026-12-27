import { memo } from "react";
import {
  openPart,
  ringsPath,
  roomKey,
  tint,
} from "@/features/map-view/rooms-data";
import { useEdited } from "@/features/map-view/zone-edit";
import { useChecks } from "@/stores/checks";

/** Props for {@link ZoneArea}. */
interface ZoneAreaProps {
  map: string;
  room: number;
  part: string;
  /** Its outline's path. */
  d: string;
  r: number;
}

/** A zone's floor, in its tint, which opens its card. Brighter while its
 * card is open. Subscribes to whether it's picked, and to
 * its outline while a change to it is saved. Memoized: a map's rooms
 * read again redraw only the zone that changed. */
export const ZoneArea = memo(function ZoneArea({
  map,
  room,
  part,
  d,
  r,
}: ZoneAreaProps) {
  const key = roomKey({ map, room, part });

  const lit = useChecks((s) => s.picked === key);

  const edited = useEdited(key);

  const colour = tint(room, part);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the zone's name is its button, this the mouse's bigger target
    <path
      data-zone={`${room}:${part}`}
      d={edited ? ringsPath(edited) : d}
      fill={colour}
      fillOpacity={lit ? 0.32 : 0.14}
      fillRule="evenodd"
      stroke={colour}
      strokeWidth={r * (lit ? 0.25 : 0.1)}
      strokeLinejoin="round"
      className="pointer-events-auto cursor-pointer hover:[fill-opacity:0.26]"
      onClick={() => openPart({ map, room, part })}
    />
  );
});
