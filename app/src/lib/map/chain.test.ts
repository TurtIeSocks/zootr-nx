import { expect, test } from "vitest";
import type { OpenedBy } from "@/bindings";
import { field, pin, state } from "@/features/map-view/fixture";
import {
  arrowsOf,
  chainText,
  edgePoint,
  groupEdges,
  joinAreas,
  levelLabel,
  reachOn,
} from "@/lib/map/chain";
import { levelFor, levelOfPin, WORLD } from "@/lib/map/levels";

const by = (check: string, ...by: OpenedBy["by"]): OpenedBy => ({ check, by });
const check = (hash: string) => ({ Check: hash });

/** The Hookshot at 1, in the field. The Longshot at 4, in the keep, needs
 * it; 2 in the field, one option of two, takes it and an event. */
const chain = [
  by("4", [check("1"), "All"]),
  by("1", ["Start", "All"]),
  by("2", [check("4"), "Any"], [{ Event: "Fake Gate" }, "Any"]),
];

const keepB1 = { area: "FakeKeep", age: 0, floor: "B1" } as const;

test("only a check opens a check with an arrow, and the pick's own arrows are blue", () => {
  expect(arrowsOf(chain, null)).toEqual([
    { from: "1", to: "4", glow: "all" },
    { from: "4", to: "2", glow: "any" },
  ]);
  expect(arrowsOf(chain, "4").map((a) => [a.from, a.glow])).toEqual([
    ["1", "all"],
    ["4", "unlocked"],
  ]);
});

test("a pin's level is its area's, on its floor in a dungeon", () => {
  const s = state();
  expect(levelOfPin(s, pin("1", "FakeField_Child", 10, 10), 0)).toEqual({
    area: "FakeField",
    age: 0,
    floor: null,
  });
  expect(levelOfPin(s, pin("4", "FakeKeep", 5, 5, "B1"), 1)).toEqual({
    area: "FakeKeep",
    age: 1,
    floor: "B1",
  });
  expect(levelOfPin(s, pin("3", "FakeField_Child", 500, 10), 0)).toBeNull();
});

test("an arrow between two pins of a level is drawn, one that leaves it ends at an edge", () => {
  const s = state();
  const arrows = arrowsOf(chain, null);

  const inField = reachOn(s, levelFor(s, field(), 0), arrows);
  expect(inField.drawn).toEqual([]);
  expect(inField.edges.map((e) => [e.pin.hash, e.out, e.glow])).toEqual([
    ["1", true, "all"],
    ["2", false, "any"],
  ]);
  expect(inField.edges.map((e) => levelLabel(s, e.at))).toEqual([
    "Fake Keep B1",
    "Fake Keep B1",
  ]);

  const inKeep = reachOn(s, keepB1, arrows);
  expect(inKeep.drawn).toEqual([]);
  expect(inKeep.edges.map((e) => [e.pin.hash, e.out, e.at.area])).toEqual([
    ["4", false, "FakeField"],
    ["4", true, "FakeField"],
  ]);

  const both = reachOn(s, levelFor(s, field(), 0), [
    { from: "1", to: "2", glow: "all" },
  ]);
  expect(both.drawn.map((d) => [d.from.hash, d.to.hash])).toEqual([["1", "2"]]);
  expect(both.edges).toEqual([]);
});

test("an arrow to a floor shown too is drawn whole, by the floor it leaves", () => {
  const s = state({
    pins: [pin("1", "FakeKeep", 5, 5, "B1"), pin("2", "FakeKeep", 9, 9, "1F")],
  });
  const up = { ...keepB1, floor: "1F" };
  const arrows = [{ from: "1", to: "2", glow: "all" as const }];
  const on = (level: typeof up | typeof keepB1) => {
    const got = reachOn(s, level, arrows, [keepB1, up]);
    return [got.drawn.length, got.edges.length];
  };
  expect(on(keepB1)).toEqual([1, 0]);
  expect(on(up)).toEqual([0, 0]);
  expect(reachOn(s, up, arrows, [up]).edges).toHaveLength(1);
});

test("a check on a pin it shares is found by that pin, and an arrow within one pin isn't drawn", () => {
  const s = state({
    pins: [
      { ...pin("1", "FakeField_Child", 10, 10), also: ["9"] },
      pin("2", "FakeField_Child", 50, 50),
    ],
  });
  const got = reachOn(s, levelFor(s, field(), 0), [
    { from: "9", to: "2", glow: "all" },
    { from: "9", to: "1", glow: "all" },
  ]);
  expect(got.drawn.map((d) => [d.from.hash, d.to.hash])).toEqual([["1", "2"]]);
  expect(got.edges).toEqual([]);
});

test("on the world map, arrows join the areas, each pair and need once", () => {
  const s = state();
  const arrows = [
    ...arrowsOf(chain, null),
    { from: "1", to: "4", glow: "all" as const },
    { from: "1", to: "2", glow: "all" as const },
  ];
  const joins = joinAreas(s, WORLD, arrows);
  expect(joins.map((j) => [j.from.name, j.to.name, j.glow])).toEqual([
    ["FakeField", "FakeKeep", "all"],
    ["FakeKeep", "FakeField", "any"],
  ]);
});

test("edges that go on in one level are grouped, in the order they come", () => {
  const s = state();
  const { edges } = reachOn(s, levelFor(s, field(), 0), [
    ...arrowsOf(chain, null),
    { from: "2", to: "4", glow: "all" },
  ]);
  const groups = groupEdges(edges);
  expect(groups.map((g) => [g.at.area, g.edges.length])).toEqual([
    ["FakeKeep", 3],
  ]);
});

test("an edge is the nearest side of the frame", () => {
  expect(edgePoint([0, 0, 100, 72], [10, 40])).toEqual([0, 40]);
  expect(edgePoint([0, 0, 100, 72], [60, 5])).toEqual([60, 0]);
  expect(edgePoint([0, 0, 100, 72], [95, 30])).toEqual([100, 30]);
  expect(edgePoint([0, 0, 100, 72], [50, 70])).toEqual([50, 72]);
  expect(edgePoint([0, 0, 100, 72], [10, 40], 3)).toEqual([3, 40]);
  expect(edgePoint([0, 0, 100, 72], [50, 70], 3)).toEqual([50, 69]);
});

test("the chain reads as text from the first check to this one, a line for each opener", () => {
  const name = (h: string) => `Check ${h}`;
  const long = [
    by("5", [check("4"), "All"], [{ Event: "Fake Gate" }, "Any"]),
    by("4", [check("1"), "All"]),
    by("1", ["Start", "All"]),
  ];
  expect(chainText(long, "5", name)).toEqual([
    { glow: "all", text: "Check 1 → Check 4 → this" },
    { glow: "any", text: "Fake Gate → this" },
  ]);
  expect(chainText(long, "1", name)).toEqual([
    { glow: "all", text: "Open from the start" },
  ]);
  expect(chainText(long, "9", name)).toEqual([]);
});

test("a chain that loops back on itself stops", () => {
  const loop = [by("1", [check("2"), "All"]), by("2", [check("1"), "All"])];
  expect(chainText(loop, "1", (h) => h)).toEqual([
    { glow: "all", text: "2 → this" },
  ]);
});

test("a level is named by its area, and its floor in a dungeon", () => {
  const s = state();
  expect(levelLabel(s, levelFor(s, field(), 0))).toBe("Fake Field");
  expect(levelLabel(s, keepB1)).toBe("Fake Keep B1");
  expect(levelLabel(s, WORLD)).toBe("World");
});
