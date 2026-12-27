import { expect, test } from "vitest";
import { tipLines } from "./tip-lines";

const hit = (y: number, slope = 3) => ({ at: [5, y, 5] as const, slope });
const floor = (y: number, water: number | null = null, slope = 12) => ({
  y,
  slope,
  water,
});

test("the floor pointed at gives its own height, slope and water", () => {
  expect(tipLines(hit(10.2), [floor(10, 1)], true, 0.8, null)).toEqual([
    "10.0 m high, 12° slope, 1.0 m of water (child swims)",
  ]);
  expect(tipLines(hit(10.2), [floor(10, 1)], false, 1.3, null)).toEqual([
    "10.0 m high, 12° slope, 1.0 m of water (adult wades)",
  ]);
});

test("a wall gives what's drawn there, and a film of water isn't told", () => {
  expect(tipLines(hit(7, 88), [], true, 0.8, null)).toEqual([
    "7.0 m high, 88° slope",
  ]);
  expect(tipLines(hit(7), [floor(7, 0.02)], true, 0.8, null)).toEqual([
    "7.0 m high, 12° slope",
  ]);
});

test("a bridge tells the floors under it, not those over it", () => {
  const floors = [floor(20), floor(10), floor(4, 2)];
  expect(tipLines(hit(10), floors, true, 0.8, null)).toEqual([
    "10.0 m high, 12° slope",
    "Under it: 4.0 m, 2.0 m of water (child swims)",
  ]);
});

test("a dungeon floor whose states move nothing here says so", () => {
  const on = (still: boolean) => ({ label: "2F", top: null, still });
  expect(tipLines(hit(7), [floor(7)], true, 0.8, on(true))).toEqual([
    "7.0 m high, 12° slope",
    "2F is drawn as placed in every state",
  ]);
  expect(tipLines(hit(7), [floor(7)], true, 0.8, on(false))).toHaveLength(1);
});
