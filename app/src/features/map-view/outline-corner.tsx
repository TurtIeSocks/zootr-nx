import { useRef } from "react";
import { closeRing, moveCorner } from "@/features/map-view/outline-draft";
import { toWorld } from "@/features/map-view/use-zoom";
import { useShell } from "@/stores/shell";

/** Props for {@link OutlineCorner}. */
interface OutlineCornerProps {
  /** Its place in the ring. */
  i: number;
  r: number;
}

/** A corner of the draft. While the ring is open the first one closes it;
 * once closed each drags, which the map doesn't take for a pan.
 * Subscribes to where it stands and whether the ring is closed. */
export function OutlineCorner({ i, r }: OutlineCornerProps) {
  const at = useShell((s) => s.pages?.outline?.points[i]);
  const closed = useShell((s) => s.pages?.outline?.closed);

  const held = useRef(false);

  const first = i === 0 && !closed;

  if (!at) return null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer; Backspace edits the ring from the keys
    <circle
      data-corner={i}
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
        if (p) moveCorner(i, [p[0], p[1]]);
      }}
      onPointerUp={(e) => {
        if (!held.current) return;
        e.stopPropagation();
        held.current = false;
        e.currentTarget.releasePointerCapture(e.pointerId);
      }}
    />
  );
}
