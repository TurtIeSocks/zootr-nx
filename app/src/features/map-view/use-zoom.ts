import {
  type SetStateAction,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import type { Box } from "@/lib/map/levels";

/** What a map shows: `box`, over the frame `whole`. */
interface View {
  whole: Box;
  box: Box;
}

/** Each kept map's last view, by its `keep`, while the window's open. */
const kept = new Map<string, View>();

// `Object.is`, not `===`: a frame read back with a NaN in it is never `===`
// to itself, and the reset below is a write in the render body, so a compare
// that can't pass re-renders the map forever.
const sameBox = (a: Box, b: Box) => a.every((n, i) => Object.is(n, b[i]));

/** Wheel zoom about the pointer, drag to pan and double-click to reset,
 * over `whole`, telling `onMove` of each. A press that doesn't move still
 * clicks what's under it. A new frame starts whole, and with `keep` the
 * view comes back as last left on the same frame. */
export function useZoom(whole: Box, onMove?: () => void, keep?: string) {
  const [view, setView] = useState((): View => {
    const last = keep ? kept.get(keep) : undefined;
    return last && sameBox(last.whole, whole) ? last : { whole, box: whole };
  });

  if (!sameBox(view.whole, whole)) setView({ whole, box: whole });

  useEffect(() => {
    if (keep) kept.set(keep, view);
  }, [keep, view]);

  const { box } = view;

  const setBox = useCallback(
    (next: SetStateAction<Box>) =>
      setView((v) => ({
        ...v,
        box: typeof next === "function" ? next(v.box) : next,
      })),
    [],
  );

  const svg = useRef<SVGSVGElement>(null);

  /** Zooms by `k` about `at`, within 40 times in and twice out. */
  const scale = (k: number, at?: readonly [number, number]) =>
    setBox(([x, z, w, d]) => {
      const [ax, az] = at ?? [x + w / 2, z + d / 2];
      const nw = Math.min(Math.max(w * k, whole[2] / 40), whole[2] * 2);
      const s = nw / w;
      return [ax - (ax - x) * s, az - (az - z) * s, nw, d * s];
    });

  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);

  const toWorld = (cx: number, cy: number) => {
    const m = svg.current?.getScreenCTM()?.inverse();
    if (!m) return null;
    const p = new DOMPoint(cx, cy).matrixTransform(m);
    return [p.x, p.y] as const;
  };

  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const at = toWorld(e.clientX, e.clientY);
      if (!at) return;
      onMove?.();
      scale(Math.exp(e.deltaY * 0.0015), at);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  });

  const handlers = {
    onPointerDown: (e: React.PointerEvent) => {
      drag.current = { x: e.clientX, y: e.clientY, moved: false };
    },
    onPointerMove: (e: React.PointerEvent<SVGSVGElement>) => {
      const d = drag.current;
      if (!d) return;
      // A release the map never saw (a menu opened by the press takes it)
      // ends the drag, or the pointer is held by the map from then on.
      if (e.buttons === 0) {
        drag.current = null;
        return;
      }
      const a = toWorld(d.x, d.y);
      const b = toWorld(e.clientX, e.clientY);
      if (!a || !b) return;
      if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) > 3) {
        // Captured only once it's a drag, so a press on a pin still clicks it.
        d.moved = true;
        e.currentTarget.setPointerCapture(e.pointerId);
        onMove?.();
      }
      if (!d.moved) return;
      setBox(([x, z, w, h]) => [x - (b[0] - a[0]), z - (b[1] - a[1]), w, h]);
      drag.current = { ...d, x: e.clientX, y: e.clientY };
    },
    onPointerUp: () => {
      drag.current = null;
    },
    onDoubleClick: () => {
      onMove?.();
      setBox(whole);
    },
  };

  // The buttons zoom about the middle, which keeps Link there while
  // following, so they don't stop it as the wheel does.
  return { box, setBox, svg, handlers, zoom: (k: number) => scale(k) };
}
