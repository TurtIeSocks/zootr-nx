import { expect, test } from "vitest";
import type { Rings } from "@/lib/map/rings";
import { snapRings, snapTo } from "@/lib/map/snap";

const SQUARE: Rings = [
  [
    [0, 0],
    [40, 0],
    [40, 40],
    [0, 40],
  ],
];

test.each([
  ["a corner, though an edge is nearer", [3, 1], [0, 0]],
  ["an edge", [20, 3], [20, 0]],
  ["the edge back to the first corner", [-2, 20], [0, 20]],
  ["the nearer of two shapes", [48, 20], [50, 20]],
] as const)("a point snaps to %s", (_, p, to) => {
  const beside: Rings = [
    [
      [50, 0],
      [90, 0],
      [90, 40],
      [50, 40],
    ],
  ];
  expect(snapTo([...p], [SQUARE, beside], 5)).toEqual(to);
});

test("a point too far from every border, or with none, snaps to nothing", () => {
  expect(snapTo([20, 20], [SQUARE], 5)).toBeNull();
  expect(snapTo([0, 0], [], 5)).toBeNull();
});

test("a shape snaps by its corner nearest a border, and stays put far from one", () => {
  const near: Rings = [
    [
      [43, 8],
      [60, 8],
      [60, 20],
    ],
  ];
  expect(snapRings(near, [SQUARE], 5)).toEqual([
    [
      [40, 8],
      [57, 8],
      [57, 20],
    ],
  ]);
  expect(snapRings(near, [SQUARE], 2)).toBe(near);
});
