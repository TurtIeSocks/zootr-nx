import { memo, useRef } from "react";
import { closeRing, moveCorner } from "@/features/map-view/outline-draft";
import { toWorld } from "@/features/map-view/use-zoom";
import { useShell } from "@/stores/shell";

/** Props for {@link OutlineCorner}. */
interface OutlineCornerProps {
  /** Its ring's place in the draft. */
  ring: number;
  /** Its place in the ring. */
  i: number;
  r: number;
}

/** A corner of the draft. While the draft is open, its last ring's first
 * corner closes it; once closed each drags, which the map doesn't take for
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

  const held = useRef(false);

  const first = i === 0 && last && !closed;

  if (!at) return null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer; Backspace edits the ring from the keys
    <circle
      data-corner={`${ring}:${i}`}
      cx={at[0]}
      cy={at[1]}
      r={r * (first ? 0.7 : 0.5)}
      fill={first ? "var(--color-focus)" : "var(--color-surface)"}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.15}
      className={
        closed || first
          ? "pointer-events-auto cursor-pointer"
          : "pointer-events-none"
      }
      onClick={(e) => {
        e.stopPropagation();
        if (first) closeRing();
      }}
      onPointerDown={(e) => {
        if (!closed) return;
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        held.current = true;
      }}
      onPointerMove={(e) => {
        if (!held.current) return;
        e.stopPropagation();
        const p = toWorld(
          e.currentTarget.ownerSVGElement,
          e.clientX,
          e.clientY,
        );
        if (p) moveCorner(ring, i, [p[0], p[1]]);
      }}
      onPointerUp={(e) => {
        if (!held.current) return;
        e.stopPropagation();
        held.current = false;
        e.currentTarget.releasePointerCapture(e.pointerId);
      }}
    />
  );
});
