import { memo } from "react";
import { LinkArrow } from "@/features/map-view/rooms/link-arrow";
import type { RoomsWhere } from "@/features/map-view/rooms/room-spots";
import { useArrows } from "@/features/map-view/rooms/use-arrows";

/** The links between the logic's parts, an arrow each. The
 * Links layer draws those of yours, the Derived pieces layer the rest.
 * Memoized: the map redraws on every pan, which changes none of this. */
export const RoomLinks = memo(function RoomLinks({
  map,
  floor,
  frame,
  r,
}: RoomsWhere & { r: number }) {
  const arrows = useArrows({ map, floor, frame });

  return (
    <g data-room-links>
      {arrows.map((arrow) => (
        <LinkArrow key={arrow.key} arrow={arrow} r={r} />
      ))}
    </g>
  );
});
