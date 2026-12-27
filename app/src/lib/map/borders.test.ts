import { expect, test } from "vitest";
import { meeting } from "@/lib/map/borders";
import type { Rings } from "@/lib/map/rings";

/** A rectangle from (`x`, `z`). */
const box = (x: number, z: number, w = 40, h = 40): Rings => [
  [
    [x, z],
    [x + w, z],
    [x + w, z + h],
    [x, z + h],
  ],
];

const HOME = box(0, 0);

test("two shapes with a whole side in common meet on it, clear of its corners and its middle", () => {
  expect(meeting(HOME, box(40, 0))).toEqual({ at: [40, 10], touch: false });
});

test.each([
  ["part of a side", box(40, 20, 40, 80), 20, 40],
  ["a side a hundredth off, as a save rounds it", box(40.01, 0), 0, 40],
])("they meet on %s", (_, other, from, to) => {
  const met = meeting(HOME, other);
  expect(met?.touch).toBe(false);
  expect(met?.at[0]).toBeCloseTo(40, 1);
  expect(met?.at[1]).toBeGreaterThan(from);
  expect(met?.at[1]).toBeLessThan(to);
});

test("the longest border they share is the one", () => {
  // Round the corner: 30 along the top, 5 down the side.
  const round: Rings = [
    [
      [10, 0],
      [10, -20],
      [60, -20],
      [60, 5],
      [40, 5],
      [40, 0],
    ],
  ];
  const at = meeting(HOME, round)?.at ?? [0, 9];
  expect(at[1]).toBe(0);
});

test.each([
  ["corner to corner", box(40, 40), [40, 40]],
  [
    "a corner on a side",
    [
      [
        [40, 20],
        [60, 10],
        [60, 30],
      ],
    ] as Rings,
    [40, 20],
  ],
])("with no border in common they touch %s", (_, other, at) => {
  expect(meeting(HOME, other)).toEqual({ at, touch: true });
  expect(meeting(other, HOME)).toEqual({ at, touch: true });
});

test.each([
  ["a gap between them", box(42, 0)],
  ["borders that only cross", box(20, 20)],
])("%s is no meeting", (_, other) => {
  expect(meeting(HOME, other)).toBeNull();
});
