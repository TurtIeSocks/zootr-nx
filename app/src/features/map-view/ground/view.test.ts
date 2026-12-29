import { expect, test, vi } from "vitest";
import { mapShown } from "@/features/map-view/fixture";
import type { Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import { HALF } from "./sight";
import { openView } from "./view";

const SHOWN = mapShown();

test("the view comes along only as what it follows nears its edge", () => {
  const { stage } = fakeStage();
  Object.defineProperties(stage.el, {
    clientWidth: { value: 200 },
    clientHeight: { value: 100 },
  });
  const sight = { at: [0, 0, 0] as Point, far: 9, yaw: 1, tilt: 1 };
  const turn = vi.fn();
  Object.assign(stage, { sight: () => sight, turn });
  const view = openView(stage, "FakeKeep", SHOWN, [0, 0, 500, 500], []);
  view.bring([100, 5, 50]);
  expect(turn).not.toHaveBeenCalled();
  view.bring([195, 5, 50]);
  expect(turn).toHaveBeenLastCalledWith({ ...sight, at: [195, 5, 50] });
  view.bring([100, 200, 50]);
  expect(turn).toHaveBeenLastCalledWith({ ...sight, at: [100, 200, 50] });
  turn.mockClear();
  // In to 4 m from top to bottom, and not back out to 40.
  view.bring([100, 5, 50], 4);
  expect(turn).toHaveBeenLastCalledWith({
    ...sight,
    at: [100, 5, 50],
    far: 2 / HALF,
  });
  turn.mockClear();
  view.bring([100, 5, 50], 40);
  expect(turn).not.toHaveBeenCalled();
  // Off the map's picture, as in another place's room.
  view.bring([900, 5, 50]);
  expect(turn).not.toHaveBeenCalled();
  view.close();
});

test("the pointer finds the ground, or where a height would be under it", () => {
  let at: Point | null = [3, 7, 4];
  const { stage } = fakeStage(() => at);
  stage.el.getBoundingClientRect = () => new DOMRect(0, 0, 100, 100);
  const down = { at: [3, 0, 4] as Point, far: 9, yaw: 0, tilt: 0 };
  Object.assign(stage, { sight: () => down, aspect: () => 1 });
  const view = openView(stage, "FakeKeep", SHOWN, [0, 0, 500, 500], []);
  expect(view.spot(50, 50)).toEqual([3, 4, 7]);
  const [x = 0, z = 0, y] = view.spot(50, 50, 2) ?? [];
  expect([x, z]).toEqual([expect.closeTo(3), expect.closeTo(4)]);
  expect(y).toBeCloseTo(2);
  at = null;
  expect(view.spot(50, 50)).toBeNull();
  view.close();
});

test("a height is on the dungeon floor it's under the top of", () => {
  const { stage } = fakeStage();
  const floors = [
    { label: "B1", top: 90, still: false },
    { label: "1F", top: null, still: false },
  ];
  const view = openView(stage, "FakeKeep", SHOWN, [0, 0, 500, 500], floors);
  expect([80, 90, 200].map(view.floorAt)).toEqual(["B1", "1F", "1F"]);
  view.close();
  const field = openView(stage, "FakeField", SHOWN, [0, 0, 500, 500], []);
  expect(field.floorAt(80)).toBeNull();
  field.close();
});
