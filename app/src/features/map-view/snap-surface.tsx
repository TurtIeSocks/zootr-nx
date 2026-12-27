import { type ComponentProps, useState } from "react";
import { MapSurface } from "@/features/map-view/map-surface";
import { snapAt } from "@/features/map-view/snapped";
import type { Corner, Rings } from "@/lib/map/rings";

/** Props for {@link SnapSurface}. */
interface SnapSurfaceProps
  extends Pick<
    ComponentProps<typeof MapSurface>,
    "tool" | "frame" | "waiting"
  > {
  r: number;
  /** The outlines a corner snaps to. */
  borders: () => Rings[];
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
  const [mark, setMark] = useState<Corner | null>(null);

  return (
    <>
      <MapSurface
        {...surface}
        onPoint={(p, e) => onPoint(snapAt(e, p, borders()) ?? p)}
        onAim={(p, e) => setMark(snapAt(e, p, borders()))}
      />
      {mark && (
        <circle
          data-snap
          cx={mark[0]}
          cy={mark[1]}
          r={r * 0.5}
          fill="none"
          stroke="var(--color-focus)"
          strokeWidth={r * 0.2}
          className="pointer-events-none"
        />
      )}
    </>
  );
}
