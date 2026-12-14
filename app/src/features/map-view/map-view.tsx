import { ArrowLeft, Minus, Moon, Plus, Sun } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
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
import { GLASS } from "@/features/map-view/glass";
import { MapSvg } from "@/features/map-view/map-svg";
import { RoomWarps } from "@/features/map-view/room-warps";
import { unseenNote } from "@/features/map-view/unseen-note";
import { useBack } from "@/features/map-view/use-back";
import { useClock } from "@/features/map-view/use-clock";
import { hhmm, isDay } from "@/lib/clock";
import {
  areaOf,
  frameOf,
  isDungeon,
  type Level,
  picturesOf,
  WORLD,
} from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Props for {@link MapView}. */
interface MapViewProps {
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

  // biome-ignore lint/plugin: the map's pictures write it as they fail to load, and the note over its bottom reads it, siblings that meet here
  const [missing, setMissing] = useState<string[]>([]);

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
        : missing.length > 0 && missing.length === pictures.length
          ? "No map art"
          : null;

  const back = useMemo(
    () => (area ? () => onLevel({ ...WORLD, age }) : undefined),
    [area, age, onLevel],
  );

  useBack(back);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new level tries its pictures afresh
  useEffect(() => setMissing([]), [level]);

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
        onMissing={(name) => setMissing((m) => [...m, name])}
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
      <AreaSearch state={state} level={level} onLevel={onLevel} />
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
      {(clock || note) && (
        <div className="map-control absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-2">
          {clock && <Clock />}
          {note && (
            <p
              className={cn(
                GLASS,
                "rounded-full px-3 py-1 text-ink-muted text-xs",
              )}
            >
              {note}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

/** What the game's clock reads, asked again every second: nothing with
 * no game to read. Only this re-renders as it ticks. */
function Clock() {
  const clock = useClock();

  if (!clock) return null;

  return (
    <span
      className={cn(
        GLASS,
        "type-mono flex items-center gap-1.5 rounded-full px-3 py-1 text-[13px] font-medium",
      )}
    >
      {isDay(clock.hour) ? (
        <Sun aria-hidden className="size-4 shrink-0" />
      ) : (
        <Moon aria-hidden className="size-4 shrink-0" />
      )}
      {hhmm(clock)}
    </span>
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
