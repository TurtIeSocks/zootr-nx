import { memo, useMemo } from "react";
import type { Area } from "@/bindings";
import { MapText } from "@/features/map-view/map-text";
import { usePanel } from "@/features/map-view/panel-store";
import { Patch } from "@/features/map-view/patch";
import { Placed } from "@/features/map-view/placed";
import {
  type RoomsWhere,
  roomsWhere,
  shapesOn,
} from "@/features/map-view/rooms";
import { partName, tint, useOutlines } from "@/features/map-view/rooms-data";
import { stepped, strayAt } from "@/features/map-view/thin";
import { near } from "@/features/map-view/view-3d";
import type { Box, Level } from "@/lib/map/levels";
import { xyz } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link DerivedPieces}. */
interface DerivedPiecesProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** Dev mode's Derived pieces layer (draw the logic spec, 4): the pieces
 * derive cut each room's floor into, faint and under every other layer. A
 * click goes through them: they're listed in their room's card. */
export function DerivedPieces({ area, level, frame, r }: DerivedPiecesProps) {
  const on = useUi((s) => s.mapDerived);

  const dev = usePanel((s) => s.dev.on);

  const where = roomsWhere(area, level, frame);

  if (!on || !dev || !where) return null;

  return (
    <Pieces map={where.map} floor={where.floor} frame={where.frame} r={r} />
  );
}

/** Each piece in its tint, then each one's key. Memoized: the map redraws
 * on every pan, which changes none of this. */
const Pieces = memo(function Pieces({
  map,
  floor,
  frame,
  r,
}: RoomsWhere & { r: number }) {
  const outlines = useOutlines(map);

  const stray = strayAt(r);

  // Kept: a field's outlines are tens of thousands of points, and a zoom
  // redraws the layer with a new `r` and mostly the same shapes.
  const shapes = useMemo(
    () =>
      outlines.status === "ok"
        ? shapesOn(outlines.data.shapes, floor, frame)
            .filter((s) => !s.drawn)
            .map((s) => ({
              ...s,
              key: `${s.room}:${s.part}`,
              colour: tint(s.room, s.part),
            }))
        : [],
    [outlines, floor, frame],
  );

  return (
    <g data-derived-pieces opacity={0.5} className="pointer-events-none">
      {shapes.map((s) => (
        <Patch
          key={s.key}
          data-piece={s.key}
          rings={s.rings}
          stray={stray}
          on={near(s.label[1])}
          color={s.colour}
          fillOpacity={0.2}
          layer={0.5}
          strokeWidth={stepped(r) * 0.1}
        />
      ))}
      {shapes.map((s) => (
        <Placed key={s.key} at={xyz({ at: s.label })}>
          <MapText r={r} fill={s.colour}>
            {partName(s.room, s.part)}
          </MapText>
        </Placed>
      ))}
    </g>
  );
});
