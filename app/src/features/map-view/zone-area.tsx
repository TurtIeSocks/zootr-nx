import { memo } from "react";
import { ringsPath, roomKey, tint } from "@/features/map-view/rooms-data";
import { useZoneGrip } from "@/features/map-view/use-zone-grip";
import { useEdited } from "@/features/map-view/zone-edit";
import { useChecks } from "@/stores/checks";

/** Props for {@link ZoneArea}. */
interface ZoneAreaProps {
  map: string;
  room: number;
  part: string;
  /** Its outline's path. */
  d: string;
  /** Its place is hand-owned. */
  drawn: boolean;
  r: number;
}

/** A zone's floor, in its tint, which opens its card, and moves the zone
 * on a drag while every zone is edited. Brighter while its
 * card is open. Subscribes to whether it's picked, and to
 * its outline while a change to it is saved. Memoized: a map's rooms
 * read again redraw only the zone that changed. */
export const ZoneArea = memo(function ZoneArea({
  map,
  room,
  part,
  d,
  drawn,
  r,
}: ZoneAreaProps) {
  const at = { map, room, part };

  const lit = useChecks((s) => s.picked === roomKey(at));

  const edited = useEdited(roomKey(at));

  const grip = useZoneGrip(at, drawn);

  const colour = tint(room, part);

  return (
    // The zone's name is its button, this the mouse's bigger target.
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
      {...grip}
    />
  );
});
