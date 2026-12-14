import { memo, useMemo } from "react";
import type { RoomShape } from "@/bindings";
import { KeyDoors } from "@/features/map-view/rooms/key-doors";
import { RoomLabels } from "@/features/map-view/rooms/room-labels";
import { RoomLinks } from "@/features/map-view/rooms/room-links";
import { ringsPath, tint, useOutlines } from "@/features/map-view/rooms-data";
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

/** Map `map`'s parts on the floor shown: each outlined in its tint, then
 * the links between them, the small-key doors and each part's label.
 * Memoized: the map redraws on every pan, which changes none of this. */
export const RoomsOn = memo(function RoomsOn({
  map,
  floor,
  frame,
  r,
}: RoomsOnProps) {
  const outlines = useOutlines(map);

  // Kept: a field's outlines are thousands of points, and a zoom redraws
  // the layer with a new `r` and the same shapes.
  const shapes = useMemo(
    () =>
      outlines.status === "ok"
        ? outlines.data.shapes
            .filter((s) => drawn(s, floor, frame))
            .map((s) => ({ ...s, d: ringsPath(s.rings) }))
        : [],
    [outlines, floor, frame],
  );

  return (
    <g data-rooms className="pointer-events-none">
      {shapes.map((s) => (
        <path
          key={`${s.room}:${s.part}:${s.floor}`}
          d={s.d}
          fill={tint(s.room, s.part)}
          fillOpacity={0.16}
          fillRule="evenodd"
          stroke={tint(s.room, s.part)}
          strokeWidth={r * 0.1}
          strokeLinejoin="round"
        />
      ))}
      <RoomLinks map={map} shapes={shapes} r={r} />
      <KeyDoors map={map} floor={floor} frame={frame} r={r} />
      <RoomLabels map={map} shapes={shapes} r={r} />
    </g>
  );
});
