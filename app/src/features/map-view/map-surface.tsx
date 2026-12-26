import { toWorld } from "@/features/map-view/use-zoom";
import type { Box } from "@/lib/map/levels";
import { cn } from "@/lib/utils";

/** Props for {@link MapSurface}. */
interface MapSurfaceProps {
  /** Whose clicks it takes, as its `data-…-surface` names it. */
  tool: "ruler" | "outline" | "pen" | "switch" | "part";
  frame: Box;
  /** A click at `p`. */
  onPoint: (p: [number, number]) => void;
  /** A double-click's second click, where one resets the view: what the
   * first did is taken back. */
  onTwice?: () => void;
  /** The pointer goes over `p`. */
  onAim?: (p: [number, number]) => void;
  /** What the clicks need isn't read yet. */
  waiting?: boolean;
}

/** The map under a tool's clicks, over every layer that would take them. */
export function MapSurface({
  tool,
  frame,
  onPoint,
  onTwice,
  onAim,
  waiting,
}: MapSurfaceProps) {
  const at = (
    e: React.MouseEvent<SVGRectElement>,
    then: (p: [number, number]) => void,
  ) => {
    const p = toWorld(e.currentTarget.ownerSVGElement, e.clientX, e.clientY);
    if (p) then([p[0], p[1]]);
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the map's surface, where a click puts a point
    <rect
      {...{ [`data-${tool}-surface`]: "" }}
      x={frame[0]}
      y={frame[1]}
      width={frame[2]}
      height={frame[3]}
      fill="transparent"
      className={cn(
        "pointer-events-auto",
        waiting ? "cursor-wait" : "cursor-crosshair",
      )}
      onClick={(e) => (e.detail > 1 && onTwice ? onTwice() : at(e, onPoint))}
      onPointerMove={onAim && ((e) => at(e, onAim))}
    />
  );
}
