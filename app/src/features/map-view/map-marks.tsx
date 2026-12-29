import { useMemo } from "react";
import { AreaBadges } from "@/features/map-view/area-badges";
import { AreaWarps } from "@/features/map-view/area-warps";
import { ChainLayer } from "@/features/map-view/chain-layer";
import { CheckPins } from "@/features/map-view/check-pins";
import { DerivedPieces } from "@/features/map-view/derived-pieces";
import { DogMarks } from "@/features/map-view/dog-marks";
import { DoorBadges } from "@/features/map-view/door-badges";
import { ExitMarks } from "@/features/map-view/exit-marks";
import { FloorZones } from "@/features/map-view/floor-zones";
import { FollowedLink } from "@/features/map-view/followed-link";
import { GameRoomMarks } from "@/features/map-view/game-room-marks";
import { GameRooms } from "@/features/map-view/game-rooms";
import { GuessInView } from "@/features/map-view/guess-in-view";
import { HintMarks } from "@/features/map-view/hint-marks";
import { MapHooks } from "@/features/map-view/map-hooks";
import { MapObjects } from "@/features/map-view/map-objects";
import type { MapSvgProps } from "@/features/map-view/map-svg";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import { rowsAt } from "@/features/map-view/pin-rows";
import { Rooms } from "@/features/map-view/rooms";
import { RowLight } from "@/features/map-view/row-light";
import { SpreadScope } from "@/features/map-view/spread-scope";
import { useView3d } from "@/features/map-view/view-3d";
import type { Box, Point } from "@/lib/map/levels";
import { hintsOn, isDungeon, pinsOn, xz } from "@/lib/map/levels";

/** Props for {@link MapMarks}. */
interface MapMarksProps
  extends Omit<
    MapSvgProps,
    "pictures" | "onMissing" | "onMove" | "keep" | "zoomBy" | "frame"
  > {
  /** The level's picture. */
  frame: Box;
  /** A pin's radius at the size setting's 1, as the view around it
   * measures. */
  r: number;
  /** Keeps a point in view, moving the map over to it, and in to `wide` m
   * where it shows more. */
  bring: (at: Point, wide?: number) => void;
}

/** Everything on the level's picture, in order: the floors' tints, the
 * badges and exits, then the pins and what joins them, with Link over it
 * all. The view around it, flat or 3D, puts each in its place. */
export function MapMarks({
  state,
  rows,
  all,
  doors,
  level,
  area,
  frame,
  onLevel,
  picked,
  onPick,
  onHover,
  hints,
  onPickHint,
  onHoverHint,
  hidden,
  art,
  r,
  bring,
}: MapMarksProps) {
  const flat = !useView3d();

  const byHash = useMemo(
    () => new Map(rows.map((r) => [r.spot.hash, r])),
    [rows],
  );
  // Kept, because every one of these is work over the whole level and the
  // map redraws on a poll.
  const shown = useMemo(
    () => pinsOn(state, level).filter((p) => rowsAt(p, byHash).length > 0),
    [state, level, byHash],
  );
  const allByHash = useMemo(
    () => new Map(all.map((r) => [r.spot.hash, r])),
    [all],
  );
  const said = useMemo(
    () =>
      hintsOn(state, level).filter((p) => hints.some((s) => s.name === p.name)),
    [state, level, hints],
  );

  const over = (
    <>
      <Rooms area={area} level={level} frame={frame} r={r} onLevel={onLevel} />
      <HintMarks
        said={said}
        hints={hints}
        r={r}
        picked={picked}
        onPickHint={onPickHint}
        onHoverHint={onHoverHint}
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
      <DogMarks state={state} level={level} r={r} />
      <ChainLayer
        state={state}
        level={level}
        frame={frame}
        r={r}
        onLevel={onLevel}
      />
      <RowLight state={state} area={area} level={level} frame={frame} r={r} />
    </>
  );

  return (
    <>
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
          hints={hints}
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
          hints={hints}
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
      {flat ? (
        <SpreadScope
          shown={shown}
          said={said}
          place={xz}
          r={r}
          area={area}
          level={level}
          frame={frame}
        >
          {over}
        </SpreadScope>
      ) : (
        over
      )}
      <GuessInView level={level} onLevel={onLevel} bring={bring} />
      <FollowedLink
        state={state}
        level={level}
        r={r * (area ? 1.8 : 2.4)}
        bring={bring}
      />
    </>
  );
}
