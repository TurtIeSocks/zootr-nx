import { expect, test } from "vitest";
import type { Stone, StoneRead } from "@/bindings";
import { hintsByArea, stoneText } from "@/lib/checks/stones";
import { row } from "@/routes/checks/fixture";

const read = (patch: Partial<StoneRead>): StoneRead => ({
  area: "Fake Lake",
  folder: "FakeLake",
  place: "",
  item: "Fake Bow",
  hash: null,
  way: null,
  ...patch,
});

/** Read stones, one for each hint. */
const stones = (...hints: StoneRead[]): Stone[] =>
  hints.map((hint, i) => ({
    name: `FakeStone_0${i}`,
    map: "Fake Field",
    read: true,
    game: false,
    hint,
  }));

test("a stone says the area, the check when it names one, or nothing there", () => {
  expect(stoneText(read({}))).toBe("Fake Lake hides Fake Bow");
  expect(stoneText(read({ place: "Fake Chest" }))).toBe(
    "Fake Chest in Fake Lake hides Fake Bow",
  );
  expect(stoneText(read({ item: "" }))).toBe(
    "Fake Lake hides nothing you need",
  );
});

test("a stone says where a way leads", () => {
  const way = { vanilla: "Fake Woods", to: "Fake Desert" };
  const hint = read({ item: "", way });
  expect(stoneText(hint)).toBe("Fake Lake to Fake Woods leads to Fake Desert");
  // It's no item of its area's.
  expect(hintsByArea(stones(hint), [])).toEqual({});
});

test("a hint is listed under its check's own area, once", () => {
  const rows = [row("1", "Fake Field", "Fake Chest", { checked: true })];
  const own = read({ hash: "1" });
  expect(hintsByArea(stones(own, own), rows)).toEqual({
    "Fake Field": [{ area: "Fake Lake", item: "Fake Bow", done: true }],
  });
  // Another world's check, and one not on the list, keep the hint's area.
  expect(hintsByArea(stones(read({}), read({ hash: "2" })), rows)).toEqual({
    "Fake Lake": [
      { area: "Fake Lake", item: "Fake Bow", done: false },
      { area: "Fake Lake", item: "Fake Bow", done: false },
    ],
  });
});

test("a barren area is listed where its checks are, once", () => {
  const rows = [row("1", "Fake Field", "Fake Chest")];
  const field = read({ area: "Fake Field", folder: "Fake Field", item: "" });
  // The lake's checks are listed under the field's heading.
  const lake = read({ folder: "Fake Field", item: "" });
  expect(hintsByArea(stones(field, lake, lake), rows)).toEqual({
    "Fake Field": [
      { area: "Fake Field", item: "", done: false },
      { area: "Fake Lake", item: "", done: false },
    ],
  });
});
