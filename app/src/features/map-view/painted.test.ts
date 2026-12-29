import { expect, test } from "vitest";
import { filled, partOf } from "@/features/map-view/painted";
import type { Drawn } from "@/features/map-view/picture";
import type { Box } from "@/lib/map/levels";

/** A 10 by 8 picture that draws on the pixels `on` says. */
const drawn = (on: (x: number, y: number) => boolean): Drawn => ({
  wide: 10,
  tall: 8,
  at: on,
});

test("the painted part reaches from the first pixel drawn to the last", () => {
  const part = partOf(drawn((x, y) => x >= 2 && x < 7 && y >= 4 && y < 6));
  expect(part).toEqual([0.2, 0.5, 0.5, 0.25]);
  expect(partOf(drawn(() => true))).toEqual([0, 0, 1, 1]);
  expect(partOf(drawn(() => false))).toBeNull();
});

test("what fills the view has room round it, and only a mark takes it past the picture", () => {
  const whole: Box = [100, 200, 100, 50];
  const near = (box: Box) => box.map((n) => Math.round(n * 10) / 10);
  // 40 m deep in a frame twice as wide as deep: 80 m wide, 3% of it round.
  const part: Box = [0.4, 0.1, 0.2, 0.8];
  expect(near(filled(whole, part, []))).toEqual([137.6, 202.6, 24.8, 44.8]);
  // A mark past the paint is held too.
  expect(near(filled(whole, part, [[180, 220]]))).toEqual([
    137.6, 202.6, 44.8, 44.8,
  ]);
  expect(filled(whole, [0, 0, 1, 1], [])).toEqual(whole);
  expect(filled(whole, [0, 0, 1, 1], [[150, 200]])).toEqual([
    100, 197, 100, 53,
  ]);
});
