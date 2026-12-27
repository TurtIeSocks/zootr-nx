import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useShell } from "@/stores/shell";
import { fakeStage } from "@/test/fake-stage";
import type { Sight } from "./sight";
import { withGame } from "./with-game";

const LOOK = { at: [3, 0, 4] as const, yaw: 1, pitch: -0.5 };

let close = () => {};
beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  close();
  vi.useRealTimers();
  useShell.setState({ pages: undefined });
});

/** A view that turns with the game, and how far round it is. */
function open(tilts = false) {
  const { stage } = fakeStage();
  let sight: Sight = { at: [0, 0, 0], far: 40, yaw: 0, tilt: 0.7 };
  const reveal = vi.fn();
  Object.assign(stage, {
    sight: () => sight,
    turn: (next: Sight) => {
      sight = next;
    },
    pin: () => {},
    reveal,
  });
  const game = withGame(stage, tilts);
  close = game.close;
  return { stage, game, reveal, sight: () => sight };
}
const wait = () => vi.advanceTimersByTime(3000);
const press = (el: EventTarget, type: string) =>
  el.dispatchEvent(new PointerEvent(type, { bubbles: true }));

test("the map turns to the camera's look with Link in the middle, and leans only if asked", () => {
  const flat = open();
  flat.game.to(LOOK);
  wait();
  expect(flat.sight()).toMatchObject({ at: LOOK.at, far: 40, tilt: 0.7 });
  expect(Math.cos(flat.sight().yaw - LOOK.yaw)).toBeCloseTo(-1);
  expect(flat.reveal).toHaveBeenLastCalledWith(null);
  close();
  const leant = open(true);
  leant.game.to(LOOK);
  wait();
  expect(leant.sight().tilt).toBeCloseTo(Math.PI / 2 - 0.5);
  expect(leant.reveal).toHaveBeenLastCalledWith(LOOK.at);
});

test("it holds still while a button is down on it, and goes on after", () => {
  const { stage, game, sight } = open();
  const was = sight();
  press(stage.canvas, "pointerdown");
  game.to(LOOK);
  wait();
  expect(sight()).toBe(was);
  press(window, "pointerup");
  wait();
  expect(sight().at).toEqual(LOOK.at);
});

test.each([
  ["drawing", { pen: true }],
  ["measuring", { ruler: true }],
])("it holds still while she's %s, and goes on after", (_, pages) => {
  const { game, sight } = open();
  const was = sight();
  useShell.setState({ pages });
  game.to(LOOK);
  wait();
  expect(sight()).toBe(was);
  useShell.setState({ pages: {} });
  game.to(LOOK);
  wait();
  expect(sight().at).toEqual(LOOK.at);
});
