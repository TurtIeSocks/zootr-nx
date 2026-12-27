import {
  type RefObject,
  useCallback,
  useImperativeHandle,
  useMemo,
} from "react";
import type { Area, DoorRow, MapState, Row, Stone } from "@/bindings";
import { deselect } from "@/features/map-view/dev-picks";
import { FloorImages } from "@/features/map-view/floor-images";
import { MapMarks } from "@/features/map-view/map-marks";
import { MapPickLayer } from "@/features/map-view/map-pick-layer";
import { Marquee } from "@/features/map-view/marquee";
import { OutlineLayer } from "@/features/map-view/outline-layer";
import { usePanelStore } from "@/features/map-view/panel-store";
import { PenLayer } from "@/features/map-view/pen-layer";
import { rowsAt } from "@/features/map-view/pin-rows";
import { RulerLayer } from "@/features/map-view/ruler-layer";
import { useZoom } from "@/features/map-view/use-zoom";
import { ZoneCorners } from "@/features/map-view/zone-corners";
import type { Point } from "@/lib/map/levels";
import { type Box, inside, type Level, pinsOn, xz } from "@/lib/map/levels";

/** Props for {@link MapSvg}. */
export interface MapSvgProps {
  state: MapState;
  /** The rows the filter keeps: only theirs get pins. */
  rows: Row[];
  /** Every row, for the counts on badges. */
  all: Row[];
  doors: DoorRow[];
  level: Level;
  /** The area shown, none on the world map. */
  area: Area | undefined;
  /** The level's picture, none when there is no art for it. */
  frame: Box | null;
  /** The pictures to lay under the pins. */
  pictures: string[];
  /** A picture didn't load. */
  onMissing: (name: string) => void;
  onLevel: (level: Level) => void;
  picked: string | null;
  onPick: (row: Row) => void;
  onHover?: (row: Row | null) => void;
  stones: Stone[];
  onPickStone?: (stone: Stone) => void;
  onHoverStone?: (stone: Stone | null) => void;
  onMove?: () => void;
  hidden?: Set<string>;
  art?: boolean;
  keep?: string;
  /** Takes the function that zooms the map by a factor, for its buttons. */
  zoomBy: RefObject<((k: number) => void) | null>;
}

/** The level's pictures, with its badges, exits, stones and pins over them,
 * as one SVG: wheel to zoom about the pointer, drag to pan, double-click to
 * see it whole. A click on nothing closes dev mode's card. The zoom and pan are its own, so a pan redraws only this.
 * Its pins are memoized, so keep the callbacks handed in stable. */
export function MapSvg({
  state,
  rows,
  level,
  area,
  frame,
  pictures,
  onMissing,
  onMove,
  keep,
  zoomBy,
  ...marks
}: MapSvgProps) {
  const store = usePanelStore();

  // In dev mode a shift drag selects the checks of every pin in its box,
  // the pins drawn when it ends.
  const boxed = () => {
    if (!store.getState().dev.on) return null;
    const byHash = new Map(rows.map((r) => [r.spot.hash, r]));
    return (b: Box) =>
      store.getState().select(
        pinsOn(state, level)
          .filter((p) => inside(b, ...xz(p)))
          .flatMap((p) => rowsAt(p, byHash).map((r) => r.spot.hash)),
        true,
      );
  };

  const whole = useMemo((): Box => frame ?? [0, 0, 1, 1], [frame]);

  const { box, setBox, svg, handlers, zoom, marquee } = useZoom(
    whole,
    onMove,
    keep,
    boxed,
    deselect,
  );
  useImperativeHandle(zoomBy, () => zoom);

  const r = box[2] / 110;

  const bring = useCallback(
    ([x, , z]: Point) => {
      // Off the picture there's nothing to see round it.
      if (!inside(whole, x, z)) return;
      setBox((b) =>
        near(b, x, z) ? b : [x - b[2] / 2, z - b[3] / 2, b[2], b[3]],
      );
    },
    [whole, setBox],
  );

  if (!frame) return null;

  return (
    <svg
      ref={svg}
      role="img"
      aria-label={area ? `Map of ${area.label}` : "World map"}
      viewBox={box.join(" ")}
      className="size-full cursor-grab touch-none select-none active:cursor-grabbing"
      {...handlers}
    >
      <FloorImages
        state={state}
        level={level}
        frame={frame}
        pictures={pictures}
        onMissing={onMissing}
      />
      <MapMarks
        {...marks}
        state={state}
        level={level}
        area={area}
        frame={frame}
        rows={rows}
        r={r}
        bring={bring}
      />
      <ZoneCorners area={area} level={level} frame={frame} r={r} />
      <PenLayer area={area} level={level} frame={frame} r={r} />
      <OutlineLayer area={area} level={level} frame={frame} r={r} />
      <RulerLayer area={area} level={level} frame={frame} r={r} />
      <MapPickLayer area={area} level={level} frame={frame} r={r} />
      {marquee && <Marquee box={marquee} r={r} />}
    </svg>
  );
}

/** Whether `(x, z)` lies well inside `box`, a tenth of it from each edge. */
function near([left, top, w, d]: Box, x: number, z: number) {
  return inside([left + w / 10, top + d / 10, w * 0.8, d * 0.8], x, z);
}
