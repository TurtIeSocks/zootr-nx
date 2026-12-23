import { expect, test } from "vitest";
import { stepped, strayAt, thin } from "@/features/map-view/thin";

const square = [
  [0, 0],
  [10, 0],
  [10, 10],
  [0, 10],
];

test("a point that strays less than asked goes, and a corner stays", () => {
  const bumped = [
    [0, 0],
    [5, 0.1],
    [10, 0],
    [10, 10],
    [0, 10],
  ];
  expect(thin([bumped], 0.2)).toEqual([square]);
  expect(thin([bumped], 0.05)).toEqual([bumped]);
});

test("a hole too small to see goes, but never a shape's every ring", () => {
  const speck = [
    [4, 4],
    [4.1, 4],
    [4, 4.1],
  ];
  expect(thin([square, speck], 0.5)).toEqual([square]);
  expect(thin([speck], 0.5)).toEqual([speck]);
});

test("the stray allowed halves by steps as the map zooms in", () => {
  expect(strayAt(8)).toBe(0.5);
  expect(strayAt(7)).toBe(0.5);
  expect(strayAt(4)).toBe(0.25);
});

test("a stepped radius holds through a small zoom, and stays near the true one", () => {
  expect(stepped(1.05)).toBe(stepped(1));
  expect(stepped(2)).toBe(2);
  for (const r of [0.3, 1.09, 5, 6.7]) {
    expect(Math.abs(stepped(r) / r - 1)).toBeLessThan(0.1);
  }
});
