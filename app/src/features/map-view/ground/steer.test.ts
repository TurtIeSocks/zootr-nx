import { afterEach, expect, test, vi } from "vitest";
import type { Box, Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import { steer } from "./steer";

const SIGHT = { at: [0, 0, 0] as Point, far: 9, yaw: 0, tilt: 1 };

let stop = () => {};

/** A picture with a mark on it, and what steering it tells. */
function open(pinned = false) {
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
  const [menu, clicked, show] = [vi.fn(), vi.fn(), vi.fn()];
  const pick = vi.fn((): ((box: Box) => void) | null => null);
  mark.addEventListener("contextmenu", menu);
  const moved = vi.fn();
  stop = steer(stage, moved, clicked, {
    pick,
    show,
    pinned: () => pinned,
  });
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
  return { stage, moved, mark, menu, clicked, turn, send, pick, show };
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

const shift = { shiftKey: true };

test("a shift-drag hands its box over in place of moving the map", () => {
  const { turn, send, pick, show } = open();
  const take = vi.fn();
  pick.mockReturnValue(take);
  send("pointerdown", 40, shift);
  send("pointermove", 10, { ...shift, clientY: 80 });
  expect(show).toHaveBeenLastCalledWith([10, 50, 30, 30]);
  expect(take).not.toHaveBeenCalled();
  send("pointerup", 10, { ...shift, clientY: 80 });
  expect(take).toHaveBeenCalledExactlyOnceWith([10, 50, 30, 30]);
  expect(show).toHaveBeenLastCalledWith(null);
  expect(turn).not.toHaveBeenCalled();
});

test("a shift-click draws no box, a box let go off the map is dropped, and with nothing to take it a shift-drag moves the map", () => {
  const { turn, send, pick, show } = open();
  const take = vi.fn();
  pick.mockReturnValue(take);
  send("pointerdown", 10, shift);
  send("pointerup", 10, shift);
  send("pointerdown", 10, shift);
  send("pointermove", 40, shift);
  send("pointermove", 50, { buttons: 0 });
  expect(show).toHaveBeenLastCalledWith(null);
  expect(take).not.toHaveBeenCalled();
  pick.mockReturnValue(null);
  send("pointerdown", 10, shift);
  send("pointermove", 40, shift);
  expect(turn).toHaveBeenCalled();
});

test("a wheel zooms about Link while the game turns the map, and a turn by hand lets go", () => {
  const { stage, moved, turn, send } = open(true);
  Object.assign(stage, { home: () => ({ ...SIGHT, far: 90 }) });
  stage.el.dispatchEvent(new WheelEvent("wheel", { deltaY: 100 }));
  expect(turn).toHaveBeenCalledWith(
    expect.objectContaining({ at: SIGHT.at, yaw: SIGHT.yaw }),
  );
  expect(moved).not.toHaveBeenCalled();
  send("pointerdown", 10, right);
  send("pointermove", 40, right);
  expect(moved).toHaveBeenCalled();
});
