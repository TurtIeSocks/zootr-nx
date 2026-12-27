import {
  type SetStateAction,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { drawing } from "@/features/map-view/outline-draft";
import type { Box } from "@/lib/map/levels";

/** What a shift press on the map takes a dragged box to: the handler
 * that gets the box, or none where a shift drag pans as any drag does. */
export type BoxPick = () => ((box: Box) => void) | null;

/** What a map shows: `box`, over the frame `whole`. */
interface View {
  whole: Box;
  box: Box;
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

/** Wheel zoom about the pointer, drag to pan and double-click to reset
 * (not while drawing, where it's two clicks), over `whole`, telling `onMove` of each. A press that doesn't move still
 * clicks what's under it. A new frame starts whole, and with `keep` the
 * view comes back as last left on the same frame. Where `onBox` gives a
 * handler, a shift drag draws a box (`marquee`) and hands it over in
 * place of panning. `onGround` is told of a click on the map itself, with
 * nothing there and no drag. */
export function useZoom(
  whole: Box,
  onMove?: () => void,
  keep?: string,
  onBox?: BoxPick,
  onGround?: () => void,
) {
  const [view, setView] = useState((): View => {
    const last = keep ? kept.get(keep) : undefined;
    return last && sameBox(last.whole, whole) ? last : { whole, box: whole };
  });

  if (!sameBox(view.whole, whole)) setView({ whole, box: whole });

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

  const { box } = view;
  const world = (cx: number, cy: number) => toWorld(svg.current, cx, cy);

  const setBox = useCallback(
    (next: SetStateAction<Box>) =>
      setView((v) => ({
        ...v,
        box: typeof next === "function" ? next(v.box) : next,
      })),
    [],
  );

  /** Zooms by `k` about `at`, within 40 times in and twice out. */
  const scale = (k: number, at?: readonly [number, number]) =>
    setBox(([x, z, w, d]) => {
      const [ax, az] = at ?? [x + w / 2, z + d / 2];
      const nw = Math.min(Math.max(w * k, whole[2] / 40), whole[2] * 2);
      const s = nw / w;
      return [ax - (ax - x) * s, az - (az - z) * s, nw, d * s];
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
        const [fx, fz] = d.pick.from;
        const [x, z] = [Math.min(fx, b[0]), Math.min(fz, b[1])];
        setMarquee([x, z, Math.abs(b[0] - fx), Math.abs(b[1] - fz)]);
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
      setBox(whole);
    },
  };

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
    setBox,
    svg,
    handlers,
    zoom: (k: number) => scale(k),
    marquee,
  };
}
