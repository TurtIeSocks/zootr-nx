import { type PointerEvent, useRef } from "react";
import { useSpot } from "@/features/map-view/use-spot";
import type { Corner } from "@/lib/map/rings";

/** How far a press moves before it's a drag, in pixels. */
const SLOP = 3;

/** How far the ground under the pointer may be from what it's on, in m,
 * before it's other ground in front of that. */
const BESIDE = 2;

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
  /** How high it is in 3D. Behind other ground it keeps to that, or it
   * would jump to what's in front of it. */
  high?: number;
  /** In 3D it always keeps to the height the press was at, not to the
   * ground. */
  level?: boolean;
}

/** A press on something. */
interface Press {
  x: number;
  y: number;
  /** Where on the map that was, once it's a drag. */
  from: Corner | null;
  /** The height the drag keeps to, none along the ground. */
  high?: number;
}

/** A press on something on the map and its drag, kept from the map, which
 * would pan: the handlers, and whether the click that ends it was one. */
export function useDrag({ move, drop, high, level }: Drag) {
  const spot = useSpot();

  const press = useRef<Press | null>(null);
  const dragged = useRef(false);

  /** Where on the map press `on` was, and the height it keeps to. */
  const begin = (el: SVGElement, on: Press) => {
    const ground = spot(el, on.x, on.y);
    const own = high ?? ground?.[2];
    if (level || Math.abs((ground?.[2] ?? NaN) - (own ?? NaN)) > BESIDE)
      on.high = own;
    return on.high === undefined ? ground : spot(el, on.x, on.y, on.high);
  };

  const release = () => {
    if (press.current?.from) drop();
    press.current = null;
  };

  return {
    dragged,
    handlers: {
      onPointerDown: (e: PointerEvent<SVGElement>) => {
        dragged.current = false;
        // Those turn the map in 3D.
        if (e.button !== 0 || e.ctrlKey || e.metaKey) return;
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        press.current = { x: e.clientX, y: e.clientY, from: null };
      },
      onPointerMove: (e: PointerEvent<SVGElement>) => {
        const on = press.current;
        if (!on) return;
        e.stopPropagation();
        const first = !on.from;
        const far = Math.hypot(e.clientX - on.x, e.clientY - on.y) > SLOP;
        if (first && !far) return;
        const from = on.from ?? begin(e.currentTarget, on);
        const p = spot(e.currentTarget, e.clientX, e.clientY, on.high);
        if (!p || !from) return;
        move(e, p, from, first);
        on.from = from;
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
