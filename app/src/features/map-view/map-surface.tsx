import { useSpot } from "@/features/map-view/use-spot";
import { useView3d } from "@/features/map-view/view-3d";
import type { Box } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";
import { cn } from "@/lib/utils";

/** What's done with the map's point under the pointer. */
type OnMap = (p: Corner, e: React.MouseEvent<SVGRectElement>) => void;

/** Props for {@link MapSurface}. */
interface MapSurfaceProps {
  /** Whose clicks it takes, as its `data-…-surface` names it. */
  tool: "ruler" | "outline" | "pen" | "switch" | "part";
  frame: Box;
  /** A click at `p`. */
  onPoint: OnMap;
  /** A double-click's second click, where one resets the view: what the
   * first did is taken back. */
  onTwice?: () => void;
  /** The pointer goes over `p`. */
  onAim?: OnMap;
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
  const view = useView3d();
  const spot = useSpot();

  const at = (e: React.MouseEvent<SVGRectElement>, then: OnMap) => {
    // The ruler measures walls too.
    const p =
      view && tool !== "ruler"
        ? view.footing(e.clientX, e.clientY)
        : spot(e.currentTarget, e.clientX, e.clientY);
    if (p) then(p, e);
  };

  // In 3D it's over the whole picture, however the map lies.
  const [x, y, width, height] = view ? [0, 0, "100%", "100%"] : frame;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the map's surface, where a click puts a point
    <rect
      {...{ [`data-${tool}-surface`]: "" }}
      x={x}
      y={y}
      width={width}
      height={height}
      fill="transparent"
      className={cn(
        "pointer-events-auto",
        waiting ? "cursor-wait" : "cursor-crosshair",
      )}
      onClick={(e) => (e.detail > 1 && onTwice ? onTwice() : at(e, onPoint))}
      // Not while a drag moves the map.
      onPointerMove={onAim && ((e) => e.buttons === 0 && at(e, onAim))}
    />
  );
}
