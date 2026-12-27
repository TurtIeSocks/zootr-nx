import type { BoxPick } from "@/features/map-view/box-select";
import { type Box, between, type Point } from "@/lib/map/levels";
import { dragged, turned, under, zoomed } from "./sight";
import type { Stage } from "./stage";

/** How far a press moves before it's a drag, in pixels. */
const SLACK = 3;

/** How far a drag turns, in radians a pixel. */
const TURN = 0.006;

/** How long after a wheel's step the next still zooms to the same ground,
 * in ms. */
const SPIN = 250;

/** A press on the picture. */
interface Press {
  x: number;
  y: number;
  moved: boolean;
  /** The ground a drag holds, none for one that turns. */
  held: Point | null;
  turns: boolean;
  /** A shift drag's: where it started, and what takes its box. */
  box: { from: [number, number]; take: (box: Box) => void } | null;
  /** It's on the ground, not on a mark. */
  ground: boolean;
  /** What a right-click's menu was asked of. */
  menu: EventTarget | null;
}

/** Where `e` is on `stage`'s picture. */
export function spotOf(stage: Stage, e: { clientX: number; clientY: number }) {
  const r = stage.el.getBoundingClientRect();
  return [
    ((e.clientX - r.left) / r.width) * 2 - 1,
    1 - ((e.clientY - r.top) / r.height) * 2,
  ] as const;
}

/** What a shift drag does, and a wheel. */
interface Tools {
  /** Whether the game keeps Link in the middle: a wheel zooms about him, and
   * the map goes on with him. */
  pinned: () => boolean;
  /** What takes its box, none where it moves the map. */
  pick: BoxPick;
  /** Shows the box as it's drawn, in the picture's pixels, or none. */
  show: (box: Box | null) => void;
}

/** Drag to move over the ground, right-drag or ⌘/Ctrl-drag to turn, wheel
 * to zoom to the pointer, double-click for the whole map: each tells
 * `onMove`. A shift drag draws a box for `tools`. A drag of a mark that keeps the pointer is the mark's. A click
 * tells `onClick`, and a right-click its mark, once it's no drag. Returns
 * what stops it. */
export function steer(
  stage: Stage,
  onMove: () => void,
  onClick: () => void,
  tools: Tools,
) {
  const { el, canvas } = stage;
  let press: Press | null = null;
  let slid = false;
  let spin: { x: number; y: number; at: Point; when: number } | null = null;

  /** The ground under `e`, or where it would be. */
  const ground = (e: MouseEvent) => {
    const spot = spotOf(stage, e);
    const s = stage.sight();
    return stage.hit(spot)?.at ?? under(s, spot, stage.aspect(), s.at[1]);
  };

  /** Where `e` is on the picture, in pixels. */
  const pixel = (e: PointerEvent): [number, number] => {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const down = (e: PointerEvent) => {
    const ground = e.target === canvas;
    // The ground's own, passed on to what lies on it.
    if (press && !ground) return;
    slid = false;
    if (e.button !== 0 && e.button !== 2) return;
    const turns = e.button === 2 || e.metaKey || e.ctrlKey;
    const take = e.shiftKey && !turns ? tools.pick() : null;
    press = {
      x: e.clientX,
      y: e.clientY,
      moved: false,
      held: null,
      turns,
      box: take && { from: pixel(e), take },
      ground,
      menu: null,
    };
  };
  const move = (e: PointerEvent) => {
    if (!press) return;
    // A release the map never saw ends the drag.
    if (e.buttons === 0) {
      press = null;
      tools.show(null);
      return;
    }
    const [dx, dy] = [e.clientX - press.x, e.clientY - press.y];
    if (!press.moved) {
      if (Math.hypot(dx, dy) <= SLACK) return;
      const on = e.target as Element;
      if (on !== el && on.hasPointerCapture?.(e.pointerId)) {
        press = null;
        return;
      }
      press.moved = true;
      el.setPointerCapture(e.pointerId);
      if (press.turns) stage.center();
      else if (!press.box)
        press.held = ground(
          new MouseEvent("press", { clientX: press.x, clientY: press.y }),
        );
      onMove();
    }
    if (press.box) return tools.show(between(press.box.from, pixel(e)));
    const s = stage.sight();
    if (press.turns) stage.turn(turned(s, -dx * TURN, -dy * TURN));
    else if (press.held)
      stage.turn(dragged(s, press.held, spotOf(stage, e), stage.aspect()));
    Object.assign(press, { x: e.clientX, y: e.clientY });
  };
  const up = (e: PointerEvent) => {
    const was = press;
    slid = !!was?.moved;
    press = null;
    tools.show(null);
    if (was?.box && was.moved) was.box.take(between(was.box.from, pixel(e)));
    if (!was || was.moved) return;
    // A mark takes its own.
    if (!was.turns && was.ground && !stage.clicked(e)) onClick();
    was.menu?.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        clientX: e.clientX,
        clientY: e.clientY,
      }),
    );
  };
  // A drag that started on a mark isn't a click on it.
  const click = (e: MouseEvent) => {
    if (slid) e.stopPropagation();
    slid = false;
  };
  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    const k = Math.exp(e.deltaY * 0.0015);
    if (tools.pinned()) {
      const s = stage.sight();
      stage.turn(zoomed(s, s.at, k, stage.home()));
      return;
    }
    const same =
      spin &&
      e.timeStamp - spin.when < SPIN &&
      Math.hypot(e.clientX - spin.x, e.clientY - spin.y) <= SLACK;
    const at = same ? spin?.at : ground(e);
    if (!at) return;
    spin = { x: e.clientX, y: e.clientY, at, when: e.timeStamp };
    onMove();
    stage.turn(zoomed(stage.sight(), at, k, stage.home()));
  };
  const double = (e: MouseEvent) => {
    if (e.target !== canvas) return;
    onMove();
    stage.turn(stage.home());
  };
  // It comes with the press on a Mac, and once that's let go elsewhere.
  const menu = (e: Event) => {
    e.preventDefault();
    if (!press && !slid) return;
    if (press) press.menu = e.target;
    e.stopPropagation();
  };

  el.addEventListener("pointerdown", down);
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerup", up);
  el.addEventListener("click", click, true);
  el.addEventListener("wheel", wheel, { passive: false });
  el.addEventListener("dblclick", double);
  el.addEventListener("contextmenu", menu, true);
  return () => {
    el.removeEventListener("pointerdown", down);
    el.removeEventListener("pointermove", move);
    el.removeEventListener("pointerup", up);
    el.removeEventListener("click", click, true);
    el.removeEventListener("wheel", wheel);
    el.removeEventListener("dblclick", double);
    el.removeEventListener("contextmenu", menu, true);
  };
}
