import { expect, test } from "vitest";
import type { Arrival } from "@/bindings";
import { area, areas, mapAge, named, title } from "@/routes/dev/areas";

const at = (place: string, area: string | null, name: string): Arrival => ({
  place,
  area,
  name,
});
/** In the order the backend lists them. */
const PLACES = [
  at("FakeTree/FakeEntrance", null, "Fake Tree"),
  at("FakeHill_Child/FakeHill_FrontOfMarket", "Fake Hill", "Market Side"),
  at("FakeHill_Child/FakeHill_FrontOfGate", "Fake Hill", "Gate Side"),
  at("FakeVillage_Adult/FakeVillage_Entrance", "Fake Village", "Hill Side"),
  at("FakeVillage_Child/FakeVillage_Entrance", "Fake Village", "Hill Side"),
];

/** Each group's heading. */
const heads = (...args: Parameters<typeof areas>) =>
  areas(...args).map((a) => a.area);

test("a map's area drops its age, and its age reads from the suffix", () => {
  expect(area("FakeVillage_Child")).toBe("FakeVillage");
  expect(area("FakeTree")).toBe("FakeTree");
  expect(mapAge("FakeVillage_Adult")).toBe("adult");
  expect(mapAge("FakeTree")).toBeUndefined();
});

test("a title names the area too, and a dungeon once", () => {
  expect(PLACES.slice(0, 2).map(title)).toEqual([
    "Fake Tree",
    "Fake Hill · Market Side",
  ]);
});

test("areas keep Link's age and maps for either age, in the order given", () => {
  const child = areas(PLACES, true, "");
  expect(child.map((a) => a.area)).toEqual([
    "Dungeons",
    "Fake Hill",
    "Fake Village",
  ]);
  expect(child[2]?.spots.map((s) => s.place)).toEqual([
    "FakeVillage_Child/FakeVillage_Entrance",
  ]);
  expect(heads(PLACES, false, "")).toEqual(["Dungeons", "Fake Village"]);
});

test("Link's area comes first, then the rest in order", () => {
  expect(heads(PLACES, true, "", "FakeVillage_Child")).toEqual([
    "Fake Village",
    "Dungeons",
    "Fake Hill",
  ]);
  expect(heads(PLACES, true, "", "FakeTree")[0]).toBe("Dungeons");
});

test("with no age known, both show", () => {
  const village = areas(PLACES, undefined, "").find(
    (a) => a.area === "Fake Village",
  );
  expect(village?.spots).toHaveLength(2);
});

test("the query's words match the names shown or the game's, any case", () => {
  expect(heads(PLACES, true, "village hill")).toEqual(["Fake Village"]);
  expect(heads(PLACES, true, "fakehill_frontofg")).toEqual(["Fake Hill"]);
  expect(heads(PLACES, true, "dungeon")).toEqual(["Dungeons"]);
});

test("a kept place the game doesn't list shows by its own name", () => {
  expect(
    named(["FakeTree/FakeEntrance", "FakeOld_Child/Gone"], PLACES),
  ).toEqual([PLACES[0], at("FakeOld_Child/Gone", "FakeOld", "Gone")]);
});
