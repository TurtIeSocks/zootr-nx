import { ArrowLeft, Minus, Plus } from "lucide-react";
import { useEffect, useMemo, useRef } from "react";
import type { DoorRow, MapState, Row, Stone } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { AgePicker } from "@/features/map-view/age-picker";
import { AreaSearch } from "@/features/map-view/area-search";
import { FloorPicker } from "@/features/map-view/floor-picker";
import { MapFoot } from "@/features/map-view/map-foot";
import { MapSvg } from "@/features/map-view/map-svg";
import { RoomWarps } from "@/features/map-view/room-warps";
import { unseenNote } from "@/features/map-view/unseen-note";
import { useBack } from "@/features/map-view/use-back";
import {
  areaOf,
  frameOf,
  isDungeon,
  type Level,
  picturesOf,
  WORLD,
} from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import type { MapPlace } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Props for {@link MapView}. */
interface MapViewProps {
  /** Where it is drawn, which its search and failed pictures are kept
   * under. */
  place: MapPlace;
  state: MapState;
  /** The rows the filter keeps: only theirs get pins. */
  rows: Row[];
  /** Every row, for the counts on badges. */
  all: Row[];
  doors: DoorRow[];
  level: Level;
  /** A level picked by hand. */
  onLevel: (level: Level) => void;
  picked: string | null;
  onPick: (row: Row) => void;
  /** The pointer or focus came onto a pin, or left it. */
  onHover?: (row: Row | null) => void;
  /** The seed's gossip stones, pinned where they stand. */
  stones?: Stone[];
  onPickStone?: (stone: Stone) => void;
  onHoverStone?: (stone: Stone | null) => void;
  /** Stacked over the map's top right corner. */
  corner?: React.ReactNode;
  /** Over the bottom right corner, above the zoom buttons. */
  follow?: React.ReactNode;
  /** Shows the age picker. Off where the age is always Link's. */
  ages?: boolean;
  /** The map dragged or zoomed by hand. */
  onMove?: () => void;
  /** Areas, by name, drawn without their pictures: the pause map would
   * leave them out. */
  hidden?: Set<string>;
  /** Draws what each done check gave whatever the map's setting says. */
  art?: boolean;
  /** Keeps the zoom and pan under this name while the window's open, so
   * the map comes back as it was left. */
  keep?: string;
  /** Shows what the game's clock reads on the map's bottom edge, while
   * there's a game to read. */
  clock?: boolean;
}

/** The level as an SVG over its pictures, its controls over its corners:
 * wheel to zoom about the pointer, drag to pan, double-click to see it
 * whole. Link's mark, where the map around it follows him, draws itself
 * from the map's store. Its pins are memoized, so keep the callbacks
 * handed in stable. */
export function MapView({
  place,
  state,
  rows,
  all,
  doors,
  level,
  onLevel,
  picked,
  onPick,
  onMove,
  hidden,
  art,
  keep,
  corner,
  follow,
  ages = true,
  onHover,
  stones = [],
  onPickStone,
  onHoverStone,
  clock,
}: MapViewProps) {
  const background = useUi((s) => s.mapBackground);

  const zoomBy = useRef<((k: number) => void) | null>(null);

  const area = areaOf(state, level);
  const { age } = level;
  const unseen = !!area && !!hidden?.has(area.name);
  const pictures = unseen ? [] : picturesOf(state, level);

  const frame = useMemo(() => frameOf(state, level), [state, level]);

  const note = !frame
    ? "No map art for this area"
    : unseen && area
      ? capital(unseenNote(area))
      : area?.plan
        ? "No map art: its floor plan"
        : null;

  const back = useMemo(
    () => (area ? () => onLevel({ ...WORLD, age }) : undefined),
    [area, age, onLevel],
  );

  useBack(back);

  // A new level tries its pictures afresh, and the map going forgets them.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new level tries its pictures afresh
  useEffect(
    () => () => useShell.setPath(`pages.mapView.${place}.missing`, undefined),
    [level, place],
  );

  // The search ends with the map.
  useEffect(
    () => () => {
      useShell.setPath(`pages.mapView.${place}.query`, undefined);
      useShell.setPath(`pages.mapView.${place}.open`, undefined);
    },
    [place],
  );

  return (
    <div
      className="relative min-h-0 flex-1 overflow-hidden"
      style={background ? { background } : undefined}
    >
      <MapSvg
        state={state}
        rows={rows}
        all={all}
        doors={doors}
        level={level}
        area={area}
        frame={frame}
        pictures={pictures}
        onMissing={(name) =>
          useShell.setPath(`pages.mapView.${place}.missing`, (m = []) => [
            ...m,
            name,
          ])
        }
        onLevel={onLevel}
        picked={picked}
        onPick={onPick}
        onHover={onHover}
        stones={stones}
        onPickStone={onPickStone}
        onHoverStone={onHoverStone}
        onMove={onMove}
        hidden={hidden}
        art={art}
        keep={keep}
        zoomBy={zoomBy}
      />
      <AreaSearch place={place} state={state} level={level} onLevel={onLevel} />
      <Corner className="top-3 left-3">
        <Tip tip="World map" side="right">
          <Button
            size="icon-sm"
            variant="secondary"
            className="shadow-md"
            aria-label="Back to the world map"
            disabled={!back}
            onClick={back}
          >
            <ArrowLeft />
          </Button>
        </Tip>
        {area && isDungeon(area) && <RoomWarps area={area} age={age} />}
      </Corner>
      {corner && <Corner className="top-3 right-3">{corner}</Corner>}
      <Corner className="top-1/2 left-3 -translate-y-1/2">
        <FloorPicker state={state} level={level} onLevel={onLevel} />
      </Corner>
      {ages && (
        <Corner className="bottom-3 left-3">
          <AgePicker state={state} level={level} onLevel={onLevel} />
        </Corner>
      )}
      <Corner className="right-3 bottom-3">
        {follow}
        {frame && (
          <>
            <Tip tip="Zoom in" side="left">
              <Button
                size="icon-sm"
                variant="secondary"
                className="shadow-md"
                aria-label="Zoom in"
                onClick={() => zoomBy.current?.(1 / STEP)}
              >
                <Plus />
              </Button>
            </Tip>
            <Tip tip="Zoom out" side="left">
              <Button
                size="icon-sm"
                variant="secondary"
                className="shadow-md"
                aria-label="Zoom out"
                onClick={() => zoomBy.current?.(STEP)}
              >
                <Minus />
              </Button>
            </Tip>
          </>
        )}
      </Corner>
      <MapFoot
        place={place}
        note={note}
        pictures={pictures.length}
        clock={clock}
      />
    </div>
  );
}

/** How far one zoom button press zooms. */
const STEP = 1.5;

/** A stack of controls over one of the map's corners. */
function Corner({
  className,
  children,
}: {
  className: string;
  children: React.ReactNode;
}) {
  return (
    <div
      className={cn("map-control absolute z-10 flex flex-col gap-1", className)}
    >
      {children}
    </div>
  );
}

/** `children` with `tip` beside it on hover. */
function Tip({
  tip,
  side,
  children,
}: {
  tip: string;
  side: "left" | "right";
  children: React.ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side={side}>{tip}</TooltipContent>
    </Tooltip>
  );
}
