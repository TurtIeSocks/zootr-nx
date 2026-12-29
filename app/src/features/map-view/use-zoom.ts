import { useCallback, useEffect, useRef, useState } from "react";
import type { BoxPick } from "@/features/map-view/box-select";
import { drawing } from "@/features/map-view/outline-draft";
import { EDGE } from "@/features/map-view/painted";
import {
  type Box,
  between,
  holding,
  inside,
  type Point,
  spanOf,
} from "@/lib/map/levels";

/** What a map shows, over the frame `whole`. */
interface View {
  whole: Box;
  /** The map it fills the view with, by its pictures: empty when it opens
   * whole. */
  map: string;
  /** Where it was moved to by hand, or to keep Link in view. None at home,
   * where it opened. */
  box: Box | null;
  /** Where Link stands past what fills the view, which home reaches out
   * to. */
  out?: readonly [number, number];
}

/** The box `view` shows, with `home` where it opened. */
function boxOf({ whole, box, out }: View, home: Box): Box {
  if (box) return box;
  if (!out) return home;
  return holding(home, [out], spanOf(home, whole) * EDGE);
}

/** The map's point under screen point (`cx`, `cy`) on `svg`, none before
 * it's laid out. */
export function toWorld(svg: SVGSVGElement | null, cx: number, cy: number) {
  const m = svg?.getScreenCTM()?.inverse();
  if (!m) return null;
  const p = new DOMPoint(cx, cy).matrixTransform(m);
  return [p.x, p.y] as const;
}

/** Whether a press on `on` lands on the map itself: its pictures, or past
 * them, and no mark, zone or tool's surface. */
const isGround = (on: EventTarget, svg: SVGSVGElement) =>
  on === svg || (on instanceof Element && on.hasAttribute("data-ground"));

/** Each kept map's last view, by its `keep`, while the window's open. */
const kept = new Map<string, View>();

// `Object.is`, not `===`: a frame read back with a NaN in it is never `===`
// to itself, and the reset below is a write in the render body, so a compare
// that can't pass re-renders the map forever.
const sameBox = (a: Box, b: Box) => a.every((n, i) => Object.is(n, b[i]));

/** Whether `(x, z)` lies well inside `box`, a tenth of it from each edge. */
function near([left, top, w, d]: Box, x: number, z: number) {
  return inside([left + w / 10, top + d / 10, w * 0.8, d * 0.8], x, z);
}

/** Wheel zoom about the pointer, drag to pan and double-click to reset
 * (not while drawing, where it's two clicks), over `whole`, opening on
 * `home`, telling `onMove` of each. A press that doesn't move still
 * clicks what's under it. A new frame starts at home, as a new `map` does
 * (the one `home` fills the view with, empty when it's all of `whole`), and
 * with `keep` the view comes back as last left on the same one. Where `onBox` gives a
 * handler, a shift drag draws a box (`marquee`) and hands it over in
 * place of panning. `onGround` is told of a click on the map itself, with
 * nothing there and no drag. */
export function useZoom(
  whole: Box,
  home: Box,
  map: string,
  onMove?: () => void,
  keep?: string,
  onBox?: BoxPick,
  onGround?: () => void,
) {
  const sameMap = (v: View) => v.map === map && sameBox(v.whole, whole);

  const [view, setView] = useState((): View => {
    const last = keep ? kept.get(keep) : undefined;
    return last && sameMap(last) ? last : { whole, map, box: null };
  });

  if (!sameMap(view)) setView({ whole, map, box: null });

  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<{
    x: number;
    y: number;
    moved: boolean;
    /** A shift drag's: where it started, and what takes its box. */
    pick?: { from: readonly [number, number]; take: (box: Box) => void };
  } | null>(null);

  // Whether the press began on the map itself and hasn't moved: a mark's
  // drag let go over it would click it too.
  const ground = useRef(false);
  const clicked = useRef(false);

  const [marquee, setMarquee] = useState<Box | null>(null);

  const box = boxOf(view, home);
  const world = (cx: number, cy: number) => toWorld(svg.current, cx, cy);

  const setBox = useCallback(
    (next: (box: Box) => Box) =>
      setView((v) => ({ ...v, box: next(boxOf(v, home)) })),
    [home],
  );

  /** Zooms by `k` about `at`, within 40 times in and twice out. */
  const scale = (k: number, at?: readonly [number, number]) =>
    setBox(([x, z, w, d]) => {
      const [ax, az] = at ?? [x + w / 2, z + d / 2];
      const now = spanOf([x, z, w, d], whole);
      const s = Math.min(Math.max(now * k, whole[2] / 40), whole[2] * 2) / now;
      return [ax - (ax - x) * s, az - (az - z) * s, w * s, d * s];
    });

  const handlers = {
    // On the way down, before a mark that keeps its press from the map.
    onPointerDownCapture: (e: React.PointerEvent<SVGSVGElement>) => {
      ground.current = !e.shiftKey && isGround(e.target, e.currentTarget);
    },
    onClickCapture: (e: React.MouseEvent<SVGSVGElement>) => {
      // What the first click did can move the map under a double-click's
      // second, which is no click on what's there now.
      if (e.detail > 1 && clicked.current) return e.stopPropagation();
      clicked.current = ground.current && isGround(e.target, e.currentTarget);
    },
    onClick: () => {
      if (clicked.current) onGround?.();
    },
    onPointerDown: (e: React.PointerEvent) => {
      const take = e.shiftKey ? onBox?.() : null;
      const from = take ? world(e.clientX, e.clientY) : null;
      const pick = take && from ? { from, take } : undefined;
      drag.current = { x: e.clientX, y: e.clientY, moved: false, pick };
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
      const a = world(d.x, d.y);
      const b = world(e.clientX, e.clientY);
      if (!a || !b) return;
      if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) > 3) {
        // Captured only once it's a drag, so a press on a pin still clicks it.
        d.moved = true;
        ground.current = false;
        e.currentTarget.setPointerCapture(e.pointerId);
        onMove?.();
      }
      if (!d.moved) return;
      if (d.pick) {
        setMarquee(between(d.pick.from, b));
        return;
      }
      setBox(([x, z, w, h]) => [x - (b[0] - a[0]), z - (b[1] - a[1]), w, h]);
      drag.current = { ...d, x: e.clientX, y: e.clientY };
    },
    onPointerUp: () => {
      const pick = drag.current?.pick;
      if (pick && marquee) pick.take(marquee);
      setMarquee(null);
      drag.current = null;
    },
    onDoubleClick: () => {
      if (drawing()) return;
      onMove?.();
      setView((v) => ({ ...v, box: null }));
    },
  };

  /** Moves the map over to a point it doesn't show well, `wide` m across at
   * most. A map filling the view stays put, and reaches out to a point past
   * what it fills it with. */
  const bring = useCallback(
    ([x, , z]: Point, wide?: number) => {
      // Off the picture there's nothing to see round it.
      if (!inside(whole, x, z)) return;
      setView((v) => {
        if (map && !wide && !v.box) {
          if (!inside(home, x, z)) return { ...v, out: [x, z] };
          return v.out ? { ...v, out: undefined } : v;
        }
        const now = boxOf(v, home);
        const k = wide ? Math.min(1, wide / spanOf(now, whole)) : 1;
        if (k === 1 && near(now, x, z)) return v;
        const [w, d] = [now[2] * k, now[3] * k];
        return { ...v, box: [x - w / 2, z - d / 2, w, d] };
      });
    },
    [whole, home, map],
  );

  useEffect(() => {
    if (keep) kept.set(keep, view);
  }, [keep, view]);

  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const at = world(e.clientX, e.clientY);
      if (!at) return;
      onMove?.();
      scale(Math.exp(e.deltaY * 0.0015), at);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  });

  // The buttons zoom about the middle, which keeps Link there while
  // following, so they don't stop it as the wheel does.
  return {
    box,
    bring,
    svg,
    handlers,
    zoom: (k: number) => scale(k),
    marquee,
  };
}
