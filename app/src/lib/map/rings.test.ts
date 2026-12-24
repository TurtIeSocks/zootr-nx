import { expect, test } from "vitest";
import { inRings, type Rings, ringsOf } from "@/lib/map/rings";

const square = (a: number, b: number): Rings[number] => [
  [a, a],
  [b, a],
  [b, b],
  [a, b],
];

test("a hole is outside, and an island in it inside", () => {
  const rings = [square(0, 10), square(2, 8), square(4, 6)];
  expect(inRings(rings, [1, 5])).toBe(true);
  expect(inRings(rings, [3, 5])).toBe(false);
  expect(inRings(rings, [5, 5])).toBe(true);
  expect(inRings(rings, [11, 5])).toBe(false);
  expect(inRings([], [5, 5])).toBe(false);
});

test("a number the bindings lost reads as zero", () => {
  expect(ringsOf([[[null, 2]]])).toEqual([[[0, 2]]]);
});
