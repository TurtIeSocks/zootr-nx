import { memo, useRef } from "react";
import { CornerDot } from "@/features/map-view/corner-dot";
import {
  closeRing,
  cutCorner,
  moveCorner,
} from "@/features/map-view/outline-draft";
import { toWorld } from "@/features/map-view/use-zoom";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** Props for {@link OutlineCorner}. */
interface OutlineCornerProps {
  /** Its ring's place in the draft. */
  ring: number;
  /** Its place in the ring. */
  i: number;
  r: number;
}

/** A corner of the draft, which a right-click deletes. While the draft is
 * open, its last ring's first corner closes it, and a click on another adds
 * none on top of it; once closed each drags, which the map doesn't take for
 * a pan. Subscribes to where it stands, and whether it can close or drag.
 * Memoized: joined floor zones have dozens, and a drag moves one. */
export const OutlineCorner = memo(function OutlineCorner({
  ring,
  i,
  r,
}: OutlineCornerProps) {
  const at = useShell((s) => s.pages?.outline?.rings[ring]?.[i]);
  const closed = useShell((s) => s.pages?.outline?.closed);
  const last = useShell((s) => s.pages?.outline?.rings.length === ring + 1);

  // Pressed, then moved: the first move is the one an undo takes back.
  const drag = useRef<"held" | "moved" | null>(null);

  const first = i === 0 && last && !closed;

  if (!at) return null;

  return (
    <CornerDot
      data-corner={`${ring}:${i}`}
      x={at[0]}
      z={at[1]}
      r={r}
      closes={first}
      onCut={() => cutCorner(ring, i)}
      className={cn(
        "pointer-events-auto",
        closed || first ? "cursor-pointer" : "cursor-crosshair",
      )}
      onClick={(e) => {
        e.stopPropagation();
        if (first) closeRing();
      }}
      onPointerDown={(e) => {
        if (!closed || e.button !== 0 || e.ctrlKey) return;
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = "held";
      }}
      onPointerMove={(e) => {
        if (!drag.current) return;
        e.stopPropagation();
        const p = toWorld(
          e.currentTarget.ownerSVGElement,
          e.clientX,
          e.clientY,
        );
        if (!p) return;
        moveCorner(ring, i, [p[0], p[1]], drag.current === "held");
        drag.current = "moved";
      }}
      onPointerUp={(e) => {
        if (!drag.current) return;
        e.stopPropagation();
        drag.current = null;
        e.currentTarget.releasePointerCapture(e.pointerId);
      }}
    />
  );
});
