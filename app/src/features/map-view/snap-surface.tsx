import { type ComponentProps, useState } from "react";
import { MapSurface } from "@/features/map-view/map-surface";
import { OnFloor } from "@/features/map-view/on-floor";
import { snapAt } from "@/features/map-view/snapped";
import { useSpot } from "@/features/map-view/use-spot";
import { highOf, near } from "@/features/map-view/view-3d";
import type { Corner, Rings } from "@/lib/map/rings";

/** Props for {@link SnapSurface}. */
interface SnapSurfaceProps
  extends Pick<
    ComponentProps<typeof MapSurface>,
    "tool" | "frame" | "waiting"
  > {
  r: number;
  /** The outlines a corner snaps to. */
  borders: (p: Corner) => Rings[];
  /** A click at `p`, snapped. */
  onPoint: (p: Corner) => void;
}

/** The map under the clicks that put a zone's corners, which snap to the
 * other zones' borders: a dot shows where the next one would. */
export function SnapSurface({
  r,
  borders,
  onPoint,
  ...surface
}: SnapSurfaceProps) {
  const spot = useSpot();

  const [mark, setMark] = useState<Corner | null>(null);

  return (
    <>
      <MapSurface
        {...surface}
        onPoint={(p, e) => onPoint(snapAt({ e, spot }, p, borders(p)) ?? p)}
        onAim={(p, e) => setMark(snapAt({ e, spot }, p, borders(p)))}
      />
      {mark && (
        <OnFloor at={mark} on={near(highOf(mark))}>
          <circle
            data-snap
            r={r * 0.5}
            fill="none"
            stroke="var(--color-focus)"
            strokeWidth={r * 0.2}
            className="pointer-events-none"
          />
        </OnFloor>
      )}
    </>
  );
}
