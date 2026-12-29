import { Globe, Minus, Plus } from "lucide-react";
import { memo, type RefObject } from "react";
import type { Area, MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { AfterPicker } from "@/features/map-view/after-picker";
import { AgePicker } from "@/features/map-view/age-picker";
import { AreaSearch } from "@/features/map-view/area-search";
import { BackButton } from "@/features/map-view/back-button";
import { FillButton } from "@/features/map-view/fill-button";
import { FloorPicker } from "@/features/map-view/floor-picker";
import { RoomWarps } from "@/features/map-view/room-warps";
import { ThreeButton } from "@/features/map-view/three-button";
import { VariantPicker } from "@/features/map-view/variant-picker";
import { type Box, isDungeon, type Level, WORLD } from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import type { MapPlace } from "@/stores/moments-pages";

/** Props for {@link MapControls}. */
interface MapControlsProps {
  place: MapPlace;
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
  /** The area shown, none on the world map. */
  area: Area | undefined;
  /** The level's picture, none when there is no art for it. */
  frame: Box | null;
  /** Goes back a pane, none with nowhere to go. */
  back: (() => void) | undefined;
  /** Stacked over the map's top right corner. */
  corner?: React.ReactNode;
  /** Stacked at the middle of the right edge, across from the floors. */
  tools?: React.ReactNode;
  /** Over the bottom right corner, above the zoom buttons. */
  follow?: React.ReactNode;
  /** Shows the age picker. */
  ages: boolean;
  /** Holds the function that zooms the map by a factor. */
  zoomBy: RefObject<((k: number) => void) | null>;
}

/** The map's controls over its corners, and its area search. Memoized: its
 * props change with the level, not with the checks, so a check's change
 * doesn't redraw them. */
export const MapControls = memo(function MapControls({
  place,
  state,
  level,
  onLevel,
  area,
  frame,
  back,
  corner,
  tools,
  follow,
  ages,
  zoomBy,
}: MapControlsProps) {
  const { age } = level;

  return (
    <>
      <AreaSearch place={place} state={state} level={level} onLevel={onLevel} />
      <Corner className="top-3 left-3">
        <BackButton place={place} state={state} back={back} />
        {area && (
          <Tip tip="World map" side="right">
            <Button
              size="icon-sm"
              variant="secondary"
              className="shadow-md"
              aria-label="World map"
              onClick={() => onLevel({ ...WORLD, age })}
            >
              <Globe />
            </Button>
          </Tip>
        )}
        {area && isDungeon(area) && <RoomWarps area={area} age={age} />}
      </Corner>
      <Corner className="top-1/2 left-3 -translate-y-1/2">
        <FloorPicker state={state} level={level} onLevel={onLevel} />
        <VariantPicker state={state} level={level} />
        <AfterPicker state={state} level={level} />
      </Corner>
      {ages && (
        <Corner className="bottom-3 left-3">
          <AgePicker state={state} level={level} onLevel={onLevel} />
        </Corner>
      )}
      {/* One column, its middle row centered while there's room, and pushed
       * down by the row above on a short map: no row covers another. */}
      <div className="pointer-events-none absolute inset-y-3 right-3 z-10 grid grid-rows-[1fr_auto_1fr] justify-items-end gap-1">
        <Stack>{corner}</Stack>
        <Stack>{tools}</Stack>
        <Stack className="items-end self-end">
          {follow}
          {frame && (
            <>
              <ThreeButton />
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
              {/* Beside it, for a column with every tool in it is full. */}
              <div className="flex gap-1">
                <FillButton />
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
              </div>
            </>
          )}
        </Stack>
      </div>
    </>
  );
});

/** How far one zoom button press zooms. */
const STEP = 1.5;

/** Props for {@link Corner} and {@link Stack}. */
interface StackProps {
  className?: string;
  children: React.ReactNode;
}

/** A stack of controls over one of the map's corners. */
function Corner({ className, children }: StackProps) {
  return <Stack className={cn("absolute z-10", className)}>{children}</Stack>;
}

/** Controls one over another. */
function Stack({ className, children }: StackProps) {
  return (
    <div
      className={cn(
        "map-control flex flex-col gap-1 *:pointer-events-auto",
        className,
      )}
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
