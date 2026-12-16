import { expect, test } from "vitest";
import type { Variant } from "@/bindings";
import { axisOf, pickVariant } from "@/features/map-view/variants";

const way = (water: number | null, state: number | null): Variant => ({
  water,
  state,
  layers: [`${water}:${state}`],
});

test("a choice falls back to the first way at its level, then the first", () => {
  const ways = [way(1, 0), way(1, 1), way(2, null)];
  expect(pickVariant(ways, undefined, undefined)).toBe(ways[0]);
  expect(pickVariant(ways, undefined, 1)).toBe(ways[1]);
  expect(pickVariant(ways, 2, 1)).toBe(ways[2]);
  expect(pickVariant(ways, 3, 0)).toBe(ways[0]);
  expect(pickVariant([], 1, 1)).toBeUndefined();
  expect(axisOf(ways, "water")).toEqual([1, 2]);
  expect(axisOf(ways, "state")).toEqual([0, 1]);
});
