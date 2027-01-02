import { expect, test } from "vitest";
import type { Area, Link } from "@/bindings";
import {
  field,
  hintPin,
  keep,
  pin,
  room,
  roomed,
  state,
} from "@/features/map-view/fixture";
import { follow, levelOf, linkOn } from "@/lib/map/follow";
import {
  atAge,
  exitsOn,
  hintsOn,
  levelFor,
  levelOfPin,
  offMap,
  oneEach,
  picturesOf,
  pinsOn,
  rowsOn,
  spotsOn,
  stacked,
  WORLD,
} from "@/lib/map/levels";
import { hiddenAreas } from "@/lib/map/reveal";
import { row } from "@/routes/checks/fixture";

test("an area shows the pins in its frame, a dungeon those on its floor", () => {
  const s = state();
  const hashes = (level: Parameters<typeof pinsOn>[1]) =>
    pinsOn(s, level).map((p) => p.hash);
  expect(hashes({ area: "FakeField", age: 0, floor: null })).toEqual([
    "1",
    "2",
  ]);
  expect(hashes({ area: "FakeKeep", age: 0, floor: "B1" })).toEqual(["4"]);
  expect(hashes({ area: "FakeKeep", age: 0, floor: "1F" })).toEqual([]);
  expect(hashes(WORLD)).toEqual([]);
});

test("an area's marks stand at its pins and its grottos' mouths, a floor's at its pins", () => {
  const field = { area: "FakeField", age: 0, floor: null } as const;
  expect(spotsOn(roomed(), field)).toEqual([
    [10, 10],
    [40, 40],
  ]);
  expect(spotsOn(state(), { area: "FakeKeep", age: 0, floor: "1F" })).toEqual(
    [],
  );
  expect(spotsOn(state(), WORLD)).toEqual([]);
});

test("a check outside every frame, or with no pin, is listed off the map", () => {
  const rows = ["1", "3", "9"].map((h) => row(h, "Fake Field", `Check ${h}`));
  expect(offMap(state(), rows).map((r) => r.spot.hash)).toEqual(["3", "9"]);
});

test("a room's check shows on its room plan alone, where it stands", () => {
  const s = roomed();
  const on = (area: string, floor: string | null) =>
    pinsOn(s, { area, age: 0, floor }).map((p) => p.hash);
  expect(on("FakeField", null)).toEqual(["1"]);
  expect(on("FakeField_Child#c", "1F")).toEqual(["5", "6"]);
  const rows = ["1", "5", "6"].map((h) => row(h, "Fake Field", `Check ${h}`));
  expect(offMap(s, rows)).toEqual([]);
});

test("a host counts its rooms' checks, and its badge opens the room", () => {
  const s = roomed();
  const rows = ["1", "5", "6"].map((h) => row(h, "Fake Field", `Check ${h}`));
  const counted = (level: Parameters<typeof rowsOn>[1]) =>
    rowsOn(s, level, rows, new Set()).map((r) => r.spot.hash);
  expect(counted({ area: "FakeField", age: 0, floor: null })).toEqual([
    "1",
    "5",
    "6",
  ]);
  expect(counted(WORLD)).toEqual(["1", "5", "6"]);
  const room = s.areas[1];
  if (!room) throw new Error("no room");
  expect(levelFor(s, room, 1)).toEqual({
    area: "FakeField_Child#c",
    age: 0,
    floor: "1F",
  });
});

test("Follow opens the room plan whose floor Link stands on", () => {
  const s = roomed();
  const here = {
    map: "FakeField_Child",
    at: [150, 0, 90] as [number, number, number],
    floor: "1F",
    yaw: 0,
    child: true,
    area: null,
    room: null,
  };
  expect(levelOf(s, here)?.area).toBe("FakeField");
  expect(levelOf(s, { ...here, room: "FakeField_Child#c" })).toEqual({
    area: "FakeField_Child#c",
    age: 0,
    floor: "1F",
  });
});

test("an area with one picture for both ages and no floors isn't a dungeon", () => {
  const yard = field({
    name: "FakeYard",
    maps: ["FakeYard", "FakeYard"],
    pictures: ["FakeYard_Adult_00", "FakeYard_Adult_00"],
    dungeon: false,
  });
  const s = state({
    areas: [yard, keep()],
    pins: [pin("8", "FakeYard", 10, 10)],
  });
  expect(levelFor(s, yard, 1)).toEqual({
    area: "FakeYard",
    age: 1,
    floor: null,
  });
  expect(picturesOf(s, levelFor(s, yard, 1))).toEqual(["FakeYard_Adult_00"]);
  expect(pinsOn(s, levelFor(s, yard, 1)).map((p) => p.hash)).toEqual(["8"]);
});

test("an area opens at the age asked where it has that map", () => {
  const s = state();
  expect(levelFor(s, field(), 1)).toEqual({
    area: "FakeField",
    age: 0,
    floor: null,
  });
  expect(levelFor(s, keep(), 1)).toEqual({
    area: "FakeKeep",
    age: 1,
    floor: "1F",
  });
});

test("a dungeon entered from an area opens on the floor its way back stands on", () => {
  const s = state({
    links: [
      {
        map: "FakeKeep",
        to: "FakeField_Child",
        at: [5, 0, 5],
        floor: "B1",
        area: null,
        to_area: null,
      },
    ],
  });
  expect(levelFor(s, keep(), 0, field()).floor).toBe("B1");
  // From the world map, or an area it has no way to, its first floor.
  expect(levelFor(s, keep(), 0).floor).toBe("1F");
  expect(
    levelFor(s, keep(), 0, field({ maps: ["FakeHill_Child", null] })).floor,
  ).toBe("1F");
});

test("Link's spot picks between areas sharing a map", () => {
  const lake = field({ name: "FakeLake", frame: [200, 0, 100, 72] });
  const s = state({ areas: [field(), lake] });
  const here = (x: number) => ({
    map: "FakeField_Child",
    at: [x, 0, 10] as [number, number, number],
    floor: null,
    yaw: 0,
    child: true,
    area: null,
    room: null,
  });
  expect(levelOf(s, here(10))?.area).toBe("FakeField");
  expect(levelOf(s, here(250))?.area).toBe("FakeLake");
  expect(levelOf(s, { ...here(0), map: "FakeShop" })).toBeNull();
});

test("in a dungeon, whose map is both ages', Link's level takes his age", () => {
  const s = state();
  const inKeep = (child: boolean) => ({
    map: "FakeKeep",
    at: [5, 0, 7] as [number, number, number],
    floor: "B1",
    yaw: 0,
    child,
    area: null,
    room: null,
  });
  expect(levelOf(s, inKeep(false))?.age).toBe(1);
  expect(levelOf(s, inKeep(true))?.age).toBe(0);
});

test("a level takes an age only where its area has a map for it", () => {
  const s = state();
  const fieldAt = { area: "FakeField", age: 0 as const, floor: null };
  const keepAt = { area: "FakeKeep", age: 0 as const, floor: "B1" };
  expect(atAge(s, fieldAt, 1)).toEqual(fieldAt);
  expect(atAge(s, keepAt, 1)).toEqual({ ...keepAt, age: 1 });
  expect(atAge(s, WORLD, 1)).toEqual({ ...WORLD, age: 1 });
});

test("Follow has three modes, as a locate control does", () => {
  const area = { area: "FakeField", age: 0 as const, floor: null };
  const keep = { area: "FakeKeep", age: 0 as const, floor: "B1" };
  let f = follow({ mode: "off", level: WORLD }, { type: "seen", level: area });
  expect(f).toEqual({ mode: "off", level: WORLD });
  f = follow(f, { type: "button", level: area });
  expect(f).toEqual({ mode: "following", level: area });
  f = follow(f, { type: "seen", level: keep });
  expect(f).toEqual({ mode: "following", level: keep });
  expect(follow(f, { type: "seen", level: null }).level).toEqual(keep);
  // A pick or a drag leaves it on, but no longer following.
  f = follow(f, { type: "pick", level: WORLD });
  expect(f).toEqual({ mode: "on", level: WORLD });
  f = follow(f, { type: "seen", level: area });
  expect(f).toEqual({ mode: "on", level: WORLD });
  expect(
    follow({ mode: "following", level: area }, { type: "moved" }).mode,
  ).toBe("on");
  // The button from on goes back to Link, and from following turns it off.
  f = follow(f, { type: "button", level: keep });
  expect(f).toEqual({ mode: "following", level: keep });
  expect(follow(f, { type: "button", level: keep }).mode).toBe("off");
  expect(follow({ mode: "off", level: WORLD }, { type: "moved" }).mode).toBe(
    "off",
  );
  // Back follows from any mode, the minimap's way once Link moves.
  expect(follow(f, { type: "back", level: area })).toEqual({
    mode: "following",
    level: area,
  });
});

test("Link is drawn at his spot on his level, and at his area on the world", () => {
  const s = state();
  const inKeep = {
    map: "FakeKeep",
    at: [5, 0, 7] as [number, number, number],
    floor: "B1",
    yaw: 0,
    child: false,
    area: null,
    room: null,
  };
  const keepAt = (age: 0 | 1, floor: string) => ({
    area: "FakeKeep",
    age,
    floor,
  });
  expect(linkOn(s, keepAt(1, "B1"), inKeep)).toEqual([5, 7]);
  expect(linkOn(s, keepAt(0, "1F"), inKeep)).toBeNull();
  expect(
    linkOn(s, { area: "FakeField", age: 0, floor: null }, inKeep),
  ).toBeNull();
  expect(linkOn(s, WORLD, inKeep)).toEqual([0.2 * 4608, 0.2 * 3360]);
  expect(linkOn(s, WORLD, { ...inKeep, map: "FakeShop" })).toBeNull();
});

test("a level counts each check once, at its age, as its world badge does", () => {
  const both = field({ maps: ["FakeField_Child", "FakeField_Adult"] });
  const s = state({
    areas: [both, keep()],
    pins: [
      pin("1", "FakeField_Child", 10, 10),
      pin("1", "FakeField_Adult", 10, 10),
      pin("2", "FakeField_Adult", 20, 20),
      pin("4", "FakeKeep", 5, 5, "B1"),
      pin("5", "FakeKeep", 5, 5, "1F"),
    ],
  });
  const rows = ["1", "2", "4", "5"].map((h) => row(h, "Fake Field", h));
  const hashes = (
    level: Parameters<typeof rowsOn>[1],
    hidden = new Set<string>(),
  ) => rowsOn(s, level, rows, hidden).map((r) => r.spot.hash);
  expect(hashes({ area: "FakeField", age: 0, floor: null })).toEqual(["1"]);
  expect(hashes({ area: "FakeField", age: 1, floor: null })).toEqual([
    "1",
    "2",
  ]);
  // Every floor of a dungeon, not just the one drawn.
  expect(hashes({ area: "FakeKeep", age: 0, floor: "B1" })).toEqual(["4", "5"]);
  expect(hashes(WORLD)).toEqual(["1", "4", "5"]);
  expect(hashes(WORLD, new Set(["FakeKeep"]))).toEqual(["1"]);
});

test("a check stacked on another's pin is on the map and counts where it draws", () => {
  // The other puzzle's rupee stands on the same spot: one pin for both.
  const twin = { ...pin("4", "FakeKeep", 5, 5, "B1"), also: ["6"] };
  const s = state({ pins: [twin] });
  const rows = ["4", "6"].map((h) => row(h, "Fake Keep", h));
  expect(offMap(s, rows)).toEqual([]);
  const keepB1 = { area: "FakeKeep", age: 0, floor: "B1" } as const;
  expect(rowsOn(s, keepB1, rows, new Set()).map((r) => r.spot.hash)).toEqual([
    "4",
    "6",
  ]);
});

test("an area's map offers its ways into other overworld areas, at its age", () => {
  const hill = field({
    name: "FakeHill",
    label: "Fake Hill",
    maps: ["FakeHill_Child", null],
  });
  const link = (map: string, to: string, x: number): Link => ({
    map,
    to,
    at: [x, 0, 10],
    floor: null,
    area: null,
    to_area: null,
  });
  const s = state({
    areas: [field(), hill, keep()],
    links: [
      link("FakeField_Child", "FakeHill_Child", 90),
      // Off the picture, into a dungeon, and out of another map.
      link("FakeField_Child", "FakeHill_Child", 900),
      link("FakeField_Child", "FakeKeep", 20),
      link("FakeHill_Child", "FakeField_Child", 5),
    ],
  });
  const on = (age: 0 | 1) =>
    exitsOn(s, { area: "FakeField", age, floor: null }).map(
      (e) => `${e.to.label} ${e.link.at[0]}`,
    );
  expect(on(0)).toEqual(["Fake Hill 90"]);
  expect(on(1)).toEqual([]);
  expect(exitsOn(s, WORLD)).toEqual([]);
});

test("where areas share a map, a way leads to the area it lands in and shows in its own", () => {
  // The ranch lies on the field's map, its picture inside the field's.
  const ranch = field({
    name: "FakeRanch",
    label: "Fake Ranch",
    frame: [20, 0, 40, 30],
  });
  const hill = field({
    name: "FakeHill",
    label: "Fake Hill",
    maps: ["FakeHill_Child", null],
  });
  const link = (
    map: string,
    to: string,
    area: string | null,
    to_area: string,
  ): Link => ({ map, to, at: [30, 0, 10], floor: null, area, to_area });
  const s = state({
    areas: [ranch, field(), hill],
    links: [
      link("FakeHill_Child", "FakeField_Child", null, "FakeField"),
      link("FakeField_Child", "FakeField_Child", "FakeRanch", "FakeField"),
      link("FakeField_Child", "FakeField_Child", "FakeField", "FakeRanch"),
    ],
  });
  const on = (area: string) =>
    exitsOn(s, { area, age: 0, floor: null }).map((e) => e.to.label);
  expect(on("FakeHill")).toEqual(["Fake Field"]);
  expect(on("FakeRanch")).toEqual(["Fake Field"]);
  expect(on("FakeField")).toEqual(["Fake Ranch"]);
});

test("where areas share a map, each shows the pins standing in its own area", () => {
  // The ranch lies on the field's map, its picture inside the field's.
  const ranch = field({
    name: "FakeRanch",
    label: "Fake Ranch",
    frame: [20, 0, 40, 30],
  });
  const s = state({
    areas: [ranch, field()],
    pins: [
      // One in the field alone, one the field's picture shows but the game's
      // volumes put in the ranch, and one no volume names.
      pin("1", "FakeField_Child", 10, 10, null, null, "FakeField"),
      pin("2", "FakeField_Child", 30, 10, null, null, "FakeRanch"),
      pin("3", "FakeField_Child", 30, 10),
    ],
  });
  const on = (area: string) =>
    pinsOn(s, { area, age: 0, floor: null }).map((p) => p.hash);
  expect(on("FakeField")).toEqual(["1", "3"]);
  expect(on("FakeRanch")).toEqual(["2", "3"]);
});

test("where areas share a map, a pin opens the area it stands in, and a hint shows there alone", () => {
  // The field's picture covers the ranch, and comes first.
  const ranch = field({
    name: "FakeRanch",
    label: "Fake Ranch",
    frame: [20, 0, 40, 30],
  });
  const at = pin("2", "FakeField_Child", 30, 10, null, null, "FakeRanch");
  const stone = { ...hintPin("FakeStone_01", 30, 10), stands_in: "FakeRanch" };
  const s = state({ areas: [field(), ranch], pins: [at], hints: [stone] });
  expect(levelOfPin(s, at, 0)?.area).toBe("FakeRanch");
  const told = (area: string) => hintsOn(s, { area, age: 0, floor: null });
  expect(told("FakeField")).toEqual([]);
  expect(told("FakeRanch")).toEqual([stone]);
});

test("an area keeps a pin whose map names an area it draws no picture of", () => {
  // The Market's map holds the Temple of Time, which draws no picture of its
  // own: its pin stays on the Market's map.
  const s = state({
    pins: [pin("1", "FakeField_Child", 50, 50, null, null, "FakeChapel")],
  });
  const on = pinsOn(s, { area: "FakeField", age: 0, floor: null });
  expect(on.map((p) => p.hash)).toEqual(["1"]);
});

test("Link's level is the area he stands in, where areas share his map", () => {
  const ranch = field({ name: "FakeRanch", frame: [20, 0, 40, 30] });
  const s = state({ areas: [ranch, field()] });
  const here = {
    map: "FakeField_Child",
    at: [30, 0, 10] as [number, number, number],
    floor: null,
    yaw: 0,
    child: true,
    area: "FakeField",
    room: null,
  };
  expect(levelOf(s, here)?.area).toBe("FakeField");
  expect(levelOf(s, { ...here, area: null })?.area).toBe("FakeRanch");
});

test("a dungeon offers its way out on the floor it stands on", () => {
  const s = state({
    links: [
      {
        map: "FakeKeep",
        to: "FakeField_Child",
        at: [5, 0, 5],
        floor: "1F",
        area: null,
        to_area: null,
      },
    ],
  });
  const on = (floor: string) =>
    exitsOn(s, { area: "FakeKeep", age: 0, floor }).map((e) => e.to.label);
  expect(on("1F")).toEqual(["Fake Field"]);
  expect(on("B1")).toEqual([]);
});

test("a room plan hides and shows with its host", () => {
  const areas = roomed().areas;
  const hidden = (unvisited: string[]) => [
    ...hiddenAreas(areas, "visited", { unmapped: [], unvisited }),
  ];
  expect(hidden(["FakeField"])).toEqual(["FakeField", "FakeField_Child#c"]);
  expect(hidden(["FakeField_Child#c"])).toEqual([]);
});

test("a room both ages hold is found once: the one holding checks, else the age's", () => {
  const s = roomed();
  const child = { ...room(), maps: ["FakeField_Child", null] as Area["maps"] };
  const adult: Area = {
    ...room(),
    name: "FakeField_Adult#c",
    maps: [null, "FakeField_Adult"],
  };
  const other: Area = { ...adult, name: "FakeField_Adult#d", label: "Other" };
  const names = (areas: Area[], age: 0 | 1) =>
    oneEach(s, areas, age).map((a) => a.name);
  // The child's holds checks 5 and 6, the adult's none.
  expect(names([field(), adult, child, other], 1)).toEqual([
    "FakeField",
    "FakeField_Child#c",
    "FakeField_Adult#d",
  ]);
  const none = { ...s, pins: [] };
  expect(oneEach(none, [child, adult], 1).map((a) => a.name)).toEqual([
    "FakeField_Adult#c",
  ]);
  expect(oneEach(none, [adult, child], 0).map((a) => a.name)).toEqual([
    "FakeField_Child#c",
  ]);
});

test("in 3D a dungeon shows the floor picked alone, or all", () => {
  const s = state();
  const floors = (floor: string, all = false) =>
    stacked(s, { area: "FakeKeep", age: 0, floor }, all).map((l) => l.floor);
  expect(floors("B1")).toEqual(["B1"]);
  expect(floors("1F")).toEqual(["1F"]);
  expect(floors("B1", true)).toEqual(["B1", "1F"]);
  const field = { area: "FakeField", age: 0, floor: null } as const;
  expect(stacked(s, field, true)).toEqual([field]);
});
