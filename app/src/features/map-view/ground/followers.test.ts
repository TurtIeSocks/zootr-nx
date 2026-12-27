import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Projector } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import { openFollowers } from "./followers";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

const mark = (at: Point) => {
  const el = document.createElementNS("http://www.w3.org/2000/svg", "g");
  const draw = (to: Projector) => {
    el.dataset.at = String(to(at));
  };
  return { el, at, draw };
};

test("a mark goes with the view until it's stopped", () => {
  const { stage, move } = fakeStage();
  const followers = openFollowers(stage);
  const pin = mark([3, 0, 4]);
  const stop = followers.follow(pin);
  expect(pin.el.dataset.at).toBe("3,4");
  move(10);
  expect(pin.el.dataset.at).toBe("13,4");
  stop();
  move(10);
  expect(pin.el.dataset.at).toBe("13,4");
});

test("a mark behind ground is faint once the view keeps still", () => {
  const { stage, move } = fakeStage();
  const followers = openFollowers(stage);
  const [seen, behind] = [mark([0, 5, 0]), mark([0, -5, 0])];
  followers.follow(seen);
  followers.follow(behind);
  move(1);
  expect(behind.el.style.opacity).toBe("");
  vi.advanceTimersByTime(500);
  expect(seen.el.style.opacity).toBe("");
  expect(Number(behind.el.style.opacity)).toBeLessThan(1);
});
