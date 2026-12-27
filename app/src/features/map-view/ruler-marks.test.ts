import { expect, test } from "vitest";
import type { Ability } from "@/bindings";
import {
  labelsOf,
  namesOf,
  runOf,
  ticksOf,
} from "@/features/map-view/ruler-marks";

const ability = (id: string, over: Partial<Ability>): Ability => ({
  id,
  name: id,
  against: "gap",
  reach: null,
  counts: null,
  drop: null,
  height: null,
  ...over,
});

const ROWS = [
  ability("Hover", { reach: 9, counts: 7.5 }),
  ability("Hook", { against: "straight", reach: 10, height: 1 }),
  ability("Climb", { against: "up", reach: 2 }),
  ability("Jump", { reach: 5 }),
];
const level = { flat: 4, rise: null, straight: 4 };

test("the picked reaches that cross ground get ticks, nearest first", () => {
  expect(ticksOf(ROWS, ["Hover", "Climb", "Jump"], level)).toEqual([
    { id: "Jump", name: "Jump", at: 5, counts: null },
    { id: "Hover", name: "Hover", at: 9, counts: 7.5 },
  ]);
  expect(ticksOf(ROWS, [], level)).toEqual([]);
});

test("ticks nearer than their labels have room for share one", () => {
  const tick = (name: string, at: number) => ({
    id: name,
    name,
    at,
    counts: null,
  });
  const ticks = [tick("Jump", 5), tick("Hook", 6), tick("Hover", 20)];
  expect(labelsOf(ticks, 1, 0)).toEqual([
    { at: 5.5, text: "Jump, Hook" },
    { at: 20, text: "Hover" },
  ]);
  // Small enough, each has room for its own.
  expect(labelsOf(ticks, 0.1, 0)).toHaveLength(3);
  // The shared label would run over the one before it, which joins it.
  const close = [tick("Jump", 0), tick("Hook", 3), tick("Hover", 4)];
  expect(labelsOf(close, 1, 0)).toEqual([{ at: 2, text: "Jump, Hook, Hover" }]);
  expect(labelsOf(close.slice(0, 2), 1, 0)).toHaveLength(2);
  // Beside a line going down the map, each needs only its height.
  expect(labelsOf(close, 0.5, Math.PI / 2)).toHaveLength(3);
});

test("a line climbs to its end, and runs on past it on the level", () => {
  const run = runOf([0, 1, 0], [3, 9, 4]);
  expect(run.at(2.5)).toEqual([1.5, 5, 2]);
  expect(run.at(10)).toEqual([6, 9, 8]);
  expect(run.part(2.5, 10)).toEqual([
    [1.5, 5, 2],
    [3, 9, 4],
    [6, 9, 8],
  ]);
  expect(run.part(5, 10)).toHaveLength(2);
});

test("names go by where their ticks show, round the line's bend", () => {
  const tick = (name: string) => ({ id: name, name, at: 0, counts: null });
  const ticks = [tick("Jump"), tick("Hook")];
  // Over a flat line, each at its tick.
  expect(
    namesOf(
      ticks,
      [0, 0],
      [
        [50, 0],
        [100, 0],
      ],
      1,
    ),
  ).toEqual([
    { text: "Jump", x: 50, y: -1.2, beside: false },
    { text: "Hook", x: 100, y: -1.2, beside: false },
  ]);
  // Right of a steep one, and one for both where they show together.
  expect(
    namesOf(
      ticks,
      [0, 0],
      [
        [0, 50],
        [0, 51],
      ],
      1,
    ),
  ).toEqual([{ text: "Jump, Hook", x: 1, y: 50.5, beside: true }]);
  // The whole line seen end on.
  expect(
    namesOf(
      ticks,
      [5, 5],
      [
        [5, 5],
        [5, 5],
      ],
      1,
    ),
  ).toHaveLength(1);
});
