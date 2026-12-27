import { type PointerEvent, useRef } from "react";
import { toWorld } from "@/features/map-view/use-zoom";
import type { Corner } from "@/lib/map/rings";

/** How far a press moves before it's a drag, in pixels. */
const SLOP = 3;

/** What a drag of something on the map does. */
interface Drag {
  /** The pointer is at `p`, the press having begun at `from`: the drag's
   * `first` move, or a later one. */
  move: (
    e: PointerEvent<SVGElement>,
    p: Corner,
    from: Corner,
    first: boolean,
  ) => void;
  /** It's let go. */
  drop: () => void;
}

/** A press on something on the map and its drag, kept from the map, which
 * would pan: the handlers, and whether the click that ends it was one. */
export function useDrag({ move, drop }: Drag) {
  // Where the press began, and whether it has moved since.
  const press = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const dragged = useRef(false);

  const release = () => {
    if (press.current?.moved) drop();
    press.current = null;
  };

  return {
    dragged,
    handlers: {
      onPointerDown: (e: PointerEvent<SVGElement>) => {
        dragged.current = false;
        if (e.button !== 0 || e.ctrlKey) return;
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        press.current = { x: e.clientX, y: e.clientY, moved: false };
      },
      onPointerMove: (e: PointerEvent<SVGElement>) => {
        const from = press.current;
        if (!from) return;
        e.stopPropagation();
        const far = Math.hypot(e.clientX - from.x, e.clientY - from.y) > SLOP;
        if (!from.moved && !far) return;
        const svg = e.currentTarget.ownerSVGElement;
        const p = toWorld(svg, e.clientX, e.clientY);
        const start = toWorld(svg, from.x, from.y);
        if (!p || !start) return;
        move(e, [...p], [...start], !from.moved);
        from.moved = true;
        dragged.current = true;
      },
      onPointerUp: (e: PointerEvent<SVGElement>) => {
        if (!press.current) return;
        e.stopPropagation();
        e.currentTarget.releasePointerCapture(e.pointerId);
        release();
      },
      onPointerCancel: release,
    },
  };
}
