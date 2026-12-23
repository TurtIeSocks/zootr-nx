import { memo } from "react";
import { openPart, roomKey, tint } from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";

/** Props for {@link RoomArea}. */
interface RoomAreaProps {
  map: string;
  room: number;
  part: string;
  /** Its outline's path. */
  d: string;
  r: number;
}

/** A part's floor, in its tint, which opens its card. Brighter while its
 * card is open. Subscribes to whether it's picked. Memoized: a field's
 * outlines are long, and most steps of a zoom change none. */
export const RoomArea = memo(function RoomArea({
  map,
  room,
  part,
  d,
  r,
}: RoomAreaProps) {
  const lit = useChecks((s) => s.picked === roomKey({ map, room, part }));

  const colour = tint(room, part);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the part's label is its button, this the mouse's bigger target
    <path
      data-part={`${room}:${part}`}
      d={d}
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
