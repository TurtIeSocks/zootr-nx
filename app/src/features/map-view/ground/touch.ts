import type { Point } from "@/lib/map/levels";
import type { Stage } from "./stage";
import { spotOf } from "./steer";
import type { Tint, Tints } from "./tints";

/** Gives the shapes on `stage`'s ground the pointer's events, as if what
 * stands for each on the page had been under it. `put` moves that to where
 * the pointer is. Returns what stops it. */
export function touch(
  stage: Stage,
  tints: Tints,
  put: (t: Tint, at: Point) => void,
) {
  const { el } = stage;
  let on: Tint | null = null;
  let next: PointerEvent | null = null;
  let frame = 0;

  const under = (e: MouseEvent) => {
    const at = stage.hit(spotOf(stage, e))?.at;
    const tint = at && tints.under(at);
    return tint ? { tint, at } : null;
  };

  const go = (e: PointerEvent, to: { tint: Tint; at: Point } | null) => {
    if (on === (to?.tint ?? null)) return;
    const from = on;
    on = to?.tint ?? null;
    if (from) tints.touch(from, false);
    if (to) {
      tints.touch(to.tint, true);
      put(to.tint, to.at);
    }
    // React tells who the pointer left and came onto by this alone.
    (from?.el ?? el).dispatchEvent(
      new PointerEvent("pointerout", {
        bubbles: true,
        clientX: e.clientX,
        clientY: e.clientY,
        relatedTarget: on?.el ?? el,
      }),
    );
  };

  const look = () => {
    frame = 0;
    if (next) go(next, next.target === stage.canvas ? under(next) : null);
    next = null;
  };
  const move = (e: PointerEvent) => {
    // Not while a drag moves the map.
    if (e.buttons) return;
    next = e;
    frame ||= requestAnimationFrame(look);
  };
  const gone = (e: PointerEvent) => {
    next = null;
    go(e, null);
  };
  const stop = stage.clicks((e) => {
    const to = under(e);
    if (!to) return false;
    put(to.tint, to.at);
    to.tint.el.dispatchEvent(
      new MouseEvent("click", {
        bubbles: true,
        clientX: e.clientX,
        clientY: e.clientY,
        shiftKey: e.shiftKey,
      }),
    );
    return true;
  });

  el.addEventListener("pointermove", move);
  el.addEventListener("pointerleave", gone);
  return () => {
    cancelAnimationFrame(frame);
    stop();
    el.removeEventListener("pointermove", move);
    el.removeEventListener("pointerleave", gone);
  };
}
