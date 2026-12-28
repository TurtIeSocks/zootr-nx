import { expect, test } from "vitest";
import type { DevRoom, LinkLine } from "@/bindings";
import {
  checksIn,
  linksInto,
  linksOutOf,
  partLabel,
  partName,
  ringsPath,
  roomKey,
  roomOf,
} from "@/features/map-view/rooms-data";

const room = (n: number, part: string, checks: string[]): DevRoom => ({
  room: n,
  part,
  leaf: `areas/fake-keep/room-0${n}-fake`,
  name: "Fake",
  part_name: null,
  checks,
  keys: [],
  live: true,
  place: "fake-keep",
  drawn: false,
  rules: [],
  switches: [],
  exits: [],
  outline: [],
  floor: null,
  label: null,
  heights: [],
  measured: false,
  height: null,
  stays: false,
  both_ages: null,
});

const link = (
  from: [number, string],
  to: [number, string],
  needs = "always",
): LinkLine => ({
  line: {
    what: "link",
    needs,
    why: "",
    evidence: [],
    guess: false,
    yours: false,
    at: { path: "x", line: 1 },
  },
  leaf: "l",
  from_room: from[0],
  from: from[1],
  to: to[0],
  to_part: to[1],
  via: "walk",
  off: false,
  both_ages: null,
  ends: null,
  asks: { chips: [], rest: needs },
  names: [],
});

test("a room pick names its map, room and part, and a check's pick none", () => {
  const at = { map: "FakeField_Child", room: 0, part: "t" };
  expect(roomOf(roomKey(at))).toEqual(at);
  expect(roomOf("17403667611047276834")).toBeNull();
});

test("a main part is the room alone, another the room and its key", () => {
  expect(partName(12, "a")).toBe("12");
  expect(partName(12, "b")).toBe("12b");
});

test("a part goes by its name, its key after one two parts have", () => {
  const named = (key: string, part_name: string | null) => ({
    ...room(1, key, []),
    part_name,
  });
  const rooms = [
    named("a", null),
    named("b", "Fake Ledge"),
    named("c", "Fake Pond"),
    named("d", "Fake Pond"),
    named("e", null),
  ];
  const labels = rooms.map((r) => partLabel(rooms, r.room, r.part));
  expect(labels).toEqual([
    rooms[0]?.name,
    "Fake Ledge",
    "Fake Pond (1c)",
    "Fake Pond (1d)",
    "1e",
  ]);
});

test("links into and out of a part are told apart by both ends", () => {
  const links = [
    link([0, "a"], [0, "t"]),
    link([0, "t"], [1, "a"]),
    link([1, "a"], [0, "a"]),
  ];
  const at = { map: "m", room: 0, part: "t" };
  expect(linksInto(links, at)).toEqual([links[0]]);
  expect(linksOutOf(links, at)).toEqual([links[1]]);
});

test("selected checks are found once in each leaf holding them", () => {
  const rooms = [
    room(1, "a", ["1", "2"]),
    room(1, "b", ["2"]),
    room(2, "a", ["3"]),
  ];
  expect(checksIn(rooms, new Set(["2", "3", "9"]))).toEqual([
    { leaf: "areas/fake-keep/room-01-fake", hash: "2" },
    { leaf: "areas/fake-keep/room-02-fake", hash: "3" },
  ]);
});

test("rings are one path, each closed", () => {
  expect(
    ringsPath([
      [
        [0, 0],
        [1, 0],
        [1, 1],
      ],
      [[5, null]],
    ]),
  ).toBe("M0 0L1 0L1 1ZM5 0Z");
});
