import { memo, useMemo } from "react";
import type { RoomShape } from "@/bindings";
import { RoomArea } from "@/features/map-view/rooms/room-area";
import { RoomLabels } from "@/features/map-view/rooms/room-labels";
import { RoomLinks } from "@/features/map-view/rooms/room-links";
import { ringsPath, useOutlines } from "@/features/map-view/rooms-data";
import { stepped, strayAt, thin } from "@/features/map-view/thin";
import { type Box, inside, xz } from "@/lib/map/levels";

/** Props for {@link RoomsOn}. */
interface RoomsOnProps {
  /** The game map shown. */
  map: string;
  /** The dungeon floor shown, none off a dungeon. */
  floor: string | null;
  /** The area's frame on a map several areas share, none in a dungeon. */
  frame: Box | null;
  r: number;
}

/** Whether `shape` is drawn on `floor` within `frame`. */
const drawn = (shape: RoomShape, floor: string | null, frame: Box | null) =>
  shape.floor === floor &&
  (!frame || inside(frame, ...xz({ at: shape.label })));

/** Map `map`'s parts on the floor shown: each outlined in its tint (a
 * click opens its card), then
 * the links between them and each part's label.
 * Memoized: the map redraws on every pan, which changes none of this. */
export const RoomsOn = memo(function RoomsOn({
  map,
  floor,
  frame,
  r,
}: RoomsOnProps) {
  const outlines = useOutlines(map);

  const stray = strayAt(r);

  // Kept: a field's outlines are tens of thousands of points, and a zoom
  // redraws the layer with a new `r` and mostly the same shapes.
  const shapes = useMemo(
    () =>
      outlines.status === "ok"
        ? outlines.data.shapes
            .filter((s) => drawn(s, floor, frame))
            .map((s) => ({ ...s, d: ringsPath(thin(s.rings, stray)) }))
        : [],
    [outlines, floor, frame, stray],
  );

  return (
    <g data-rooms className="pointer-events-none">
      {shapes.map((s) => (
        <RoomArea
          key={`${s.room}:${s.part}:${s.floor}`}
          map={map}
          room={s.room}
          part={s.part}
          d={s.d}
          r={stepped(r)}
        />
      ))}
      <RoomLinks map={map} shapes={shapes} r={r} />
      <RoomLabels map={map} shapes={shapes} r={r} />
    </g>
  );
});
