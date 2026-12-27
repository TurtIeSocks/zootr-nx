import { expect, test, vi } from "vitest";
import type { Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import { openView } from "./view";

test("the view comes along only as what it follows nears its edge", () => {
  const { stage } = fakeStage();
  Object.defineProperties(stage.el, {
    clientWidth: { value: 200 },
    clientHeight: { value: 100 },
  });
  const sight = { at: [0, 0, 0] as Point, far: 9, yaw: 1, tilt: 1 };
  const turn = vi.fn();
  Object.assign(stage, { sight: () => sight, turn });
  const view = openView(stage, "FakeKeep", true, [0, 0, 500, 500]);
  view.bring([100, 5, 50]);
  expect(turn).not.toHaveBeenCalled();
  view.bring([195, 5, 50]);
  expect(turn).toHaveBeenLastCalledWith({ ...sight, at: [195, 5, 50] });
  view.bring([100, 200, 50]);
  expect(turn).toHaveBeenLastCalledWith({ ...sight, at: [100, 200, 50] });
  turn.mockClear();
  // Off the map's picture, as in another place's room.
  view.bring([900, 5, 50]);
  expect(turn).not.toHaveBeenCalled();
  view.close();
});
