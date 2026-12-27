import { type RefObject, useImperativeHandle, useMemo } from "react";
import type { Area, DoorRow, MapState, Row, Stone } from "@/bindings";
import { AreaBadges } from "@/features/map-view/area-badges";
import { AreaWarps } from "@/features/map-view/area-warps";
import { ChainLayer } from "@/features/map-view/chain-layer";
import { CheckPins } from "@/features/map-view/check-pins";
import { DerivedPieces } from "@/features/map-view/derived-pieces";
import { DoorBadges } from "@/features/map-view/door-badges";
import { ExitMarks } from "@/features/map-view/exit-marks";
import { FloorImages } from "@/features/map-view/floor-images";
import { FloorZones } from "@/features/map-view/floor-zones";
import { FollowedLink } from "@/features/map-view/followed-link";
import { GameRoomMarks } from "@/features/map-view/game-room-marks";
import { GameRooms } from "@/features/map-view/game-rooms";
import { MapHooks } from "@/features/map-view/map-hooks";
import { MapObjects } from "@/features/map-view/map-objects";
import { MapPickLayer } from "@/features/map-view/map-pick-layer";
import { OutlineLayer } from "@/features/map-view/outline-layer";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import { usePanelStore } from "@/features/map-view/panel-store";
import { PenLayer } from "@/features/map-view/pen-layer";
import { rowsAt } from "@/features/map-view/pin-rows";
import { Rooms } from "@/features/map-view/rooms";
import { RowLight } from "@/features/map-view/row-light";
import { RulerLayer } from "@/features/map-view/ruler-layer";
import { SpreadScope } from "@/features/map-view/spread-scope";
import { StoneMarks } from "@/features/map-view/stone-marks";
import { useZoom } from "@/features/map-view/use-zoom";
import { ZoneCorners } from "@/features/map-view/zone-corners";
import {
  type Box,
  inside,
  isDungeon,
  type Level,
  pinsOn,
  stonesOn,
  xz,
} from "@/lib/map/levels";

/** Props for {@link MapSvg}. */
interface MapSvgProps {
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
 * see it whole. The zoom and pan are its own, so a pan redraws only this.
 * Its pins are memoized, so keep the callbacks handed in stable. */
export function MapSvg({
  state,
  rows,
  all,
  doors,
  level,
  area,
  frame,
  pictures,
  onMissing,
  onLevel,
  picked,
  onPick,
  onHover,
  stones,
  onPickStone,
  onHoverStone,
  onMove,
  hidden,
  art,
  keep,
  zoomBy,
}: MapSvgProps) {
  const store = usePanelStore();

  // In dev mode a shift drag selects the checks of every pin in its box,
  // the pins drawn when it ends.
  const boxed = () =>
    store.getState().dev.on
      ? (b: Box) =>
          store.getState().select(
            shown
              .filter((p) => inside(b, ...xz(p)))
              .flatMap((p) => rowsAt(p, byHash).map((r) => r.spot.hash)),
            true,
          )
      : null;

  const whole = useMemo((): Box => frame ?? [0, 0, 1, 1], [frame]);

  const { box, setBox, svg, handlers, zoom, marquee } = useZoom(
    whole,
    onMove,
    keep,
    boxed,
  );
  useImperativeHandle(zoomBy, () => zoom);

  const r = box[2] / 110;

  const byHash = useMemo(
    () => new Map(rows.map((r) => [r.spot.hash, r])),
    [rows],
  );
  // Kept, because every one of these is work over the whole level and the
  // map redraws on a poll: `fanOut` sorts and compares every pin against
  // every other, which is 7 ms at a thousand pins and 18 ms at two thousand.
  const shown = useMemo(
    () => pinsOn(state, level).filter((p) => rowsAt(p, byHash).length > 0),
    [state, level, byHash],
  );
  const said = useMemo(
    () =>
      stonesOn(state, level).filter((p) =>
        stones.some((s) => s.name === p.name),
      ),
    [state, level, stones],
  );
  const allByHash = useMemo(
    () => new Map(all.map((r) => [r.spot.hash, r])),
    [all],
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
      <DerivedPieces area={area} level={level} frame={frame} r={r} />
      <GameRooms area={area} level={level} r={r} />
      <FloorZones area={area} level={level} r={r} />
      <OutlinedZones area={area} level={level} frame={frame} r={r} />
      <GameRoomMarks area={area} level={level} r={r} onLevel={onLevel} />
      <MapHooks area={area} level={level} r={r} />
      <MapObjects area={area} level={level} r={r} />
      {!area && (
        <AreaBadges
          state={state}
          level={level}
          hidden={hidden}
          allByHash={allByHash}
          stones={stones}
          r={r}
          onLevel={onLevel}
        />
      )}
      {!area && <AreaWarps state={state} age={level.age} r={r} />}
      {area && !isDungeon(area) && (
        <DoorBadges
          state={state}
          level={level}
          area={area}
          frame={frame}
          doors={doors}
          allByHash={allByHash}
          stones={stones}
          r={r}
          onLevel={onLevel}
        />
      )}
      <ExitMarks
        state={state}
        level={level}
        area={area}
        frame={frame}
        r={r}
        onLevel={onLevel}
      />
      <SpreadScope
        shown={shown}
        said={said}
        place={xz}
        r={r}
        area={area}
        level={level}
        frame={frame}
      >
        <Rooms
          area={area}
          level={level}
          frame={frame}
          r={r}
          onLevel={onLevel}
        />
        <StoneMarks
          said={said}
          stones={stones}
          r={r}
          picked={picked}
          onPickStone={onPickStone}
          onHoverStone={onHoverStone}
        />
        <CheckPins
          shown={shown}
          byHash={byHash}
          r={r}
          picked={picked}
          onPick={onPick}
          onHover={onHover}
          art={art}
        />
        <ChainLayer
          state={state}
          level={level}
          frame={frame}
          place={xz}
          r={r}
          onLevel={onLevel}
        />
        <RowLight state={state} area={area} level={level} frame={frame} r={r} />
      </SpreadScope>
      <FollowedLink
        state={state}
        level={level}
        r={r * (area ? 1.8 : 2.4)}
        whole={whole}
        setBox={setBox}
      />
      <ZoneCorners area={area} level={level} frame={frame} r={r} />
      <PenLayer area={area} level={level} frame={frame} r={r} />
      <OutlineLayer area={area} level={level} frame={frame} r={r} />
      <RulerLayer area={area} level={level} frame={frame} r={r} />
      <MapPickLayer area={area} level={level} frame={frame} r={r} />
      {marquee && (
        <rect
          data-marquee
          x={marquee[0]}
          y={marquee[1]}
          width={marquee[2]}
          height={marquee[3]}
          fill="var(--color-focus)"
          fillOpacity={0.12}
          stroke="var(--color-focus)"
          strokeWidth={r * 0.1}
          strokeDasharray={`${r * 0.4} ${r * 0.25}`}
          className="pointer-events-none"
        />
      )}
    </svg>
  );
}
