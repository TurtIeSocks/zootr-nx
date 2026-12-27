import { afterEach, expect, test, vi } from "vitest";
import type { Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import { steer } from "./steer";

const SIGHT = { at: [0, 0, 0] as Point, far: 9, yaw: 0, tilt: 1 };

let stop = () => {};

/** A picture with a mark on it, and what steering it tells. */
function open() {
  const { stage } = fakeStage();
  const turn = vi.fn();
  Object.assign(stage, {
    sight: () => SIGHT,
    aspect: () => 1,
    center: () => {},
    turn,
  });
  stage.el.getBoundingClientRect = () => new DOMRect(0, 0, 100, 100);
  stage.el.setPointerCapture = () => {};
  const mark = stage.el.appendChild(document.createElement("i"));
  const [menu, clicked] = [vi.fn(), vi.fn()];
  mark.addEventListener("contextmenu", menu);
  stop = steer(stage, () => {}, clicked);
  const send = (type: string, x: number, more: PointerEventInit = {}) =>
    (more.relatedTarget ?? mark).dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        clientX: x,
        clientY: 50,
        buttons: 1,
        ...more,
      }),
    );
  return { stage, mark, menu, clicked, turn, send };
}

afterEach(() => stop());

test("a drag of a mark that keeps the pointer leaves the map, and any other moves it", () => {
  const { mark, turn, send } = open();
  send("pointerdown", 10);
  send("pointermove", 40);
  expect(turn).toHaveBeenCalled();
  send("pointerup", 40);
  turn.mockClear();
  mark.hasPointerCapture = () => true;
  send("pointerdown", 10);
  send("pointermove", 40);
  expect(turn).not.toHaveBeenCalled();
});

const right = { button: 2, buttons: 2 };

test.each([
  [
    "with the press",
    ["pointerdown", "contextmenu", "pointermove", "pointerup"],
  ],
  ["once let go", ["pointerdown", "pointermove", "pointerup", "contextmenu"]],
])(
  "a right-click is its mark's and a right-drag turns, where the menu comes %s",
  (_, events) => {
    const { menu, turn, send } = open();
    const press = (to: number) => {
      for (const type of events)
        send(type, type === "pointerdown" ? 10 : to, right);
    };
    press(40);
    expect(turn).toHaveBeenCalled();
    expect(menu).not.toHaveBeenCalled();
    press(10);
    expect(menu).toHaveBeenCalledTimes(1);
  },
);

test("a click on nothing says so, one on a mark doesn't", () => {
  const { stage, clicked, send } = open();
  send("pointerdown", 10);
  send("pointerup", 10);
  expect(clicked).not.toHaveBeenCalled();
  const ground = { relatedTarget: stage.canvas };
  send("pointerdown", 10, ground);
  send("pointerup", 10, ground);
  expect(clicked).toHaveBeenCalledTimes(1);
});
