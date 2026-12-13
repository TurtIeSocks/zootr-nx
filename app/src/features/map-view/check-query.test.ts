import { expect, test } from "vitest";
import type { Row } from "@/bindings";
import { matcher } from "@/features/map-view/check-query";
import type { DevView } from "@/features/map-view/dev-view";
import { nameOf } from "@/lib/checks/rows";
import { row } from "@/routes/checks/fixture";

const dev = (on: boolean): DevView => ({
  on,
  undealt: new Set(),
  pinned: new Set(),
  logic: { disk: true, error: null, rules: { "1": "guess" }, version: 1 },
});

const mido = row("1", "Kokiri Forest", "Mido's Chest", {
  spot: {
    ...row("1", "Kokiri Forest", "Mido's Chest").spot,
    place: "Mido's Chest",
    need_words: "Slingshot and Explosives",
    item_name: "Fairy Ocarina",
    chest_name: "Blue Rupee",
    kind: "chest",
  },
});
const saria = row("2", "Lost Woods", "Saria's Gift");
const rows = [mido, saria];

/** The names `query` keeps, with dev mode `on`. */
const kept = (query: string, on = true) =>
  rows.filter(matcher(query, dev(on))).map((r: Row) => nameOf(r));

test("plain words search the name alone", () => {
  expect(kept("ocarina")).toEqual([]);
  expect(kept("chest mido")).toEqual(["Mido's Chest"]);
  expect(kept("")).toEqual(["Mido's Chest", "Saria's Gift"]);
});

test("a tag searches its field", () => {
  expect(kept("holds:ocarina")).toEqual(["Mido's Chest"]);
  expect(kept("has:ocarina")).toEqual(["Mido's Chest"]);
  expect(kept("have:ocarina")).toEqual(["Mido's Chest"]);
  expect(kept("needs:explosives")).toEqual(["Mido's Chest"]);
  expect(kept("was:rupee")).toEqual(["Mido's Chest"]);
  expect(kept("kind:chest")).toEqual(["Mido's Chest"]);
  expect(kept("rule:guess")).toEqual(["Mido's Chest"]);
  expect(kept("area:lost")).toEqual(["Saria's Gift"]);
  expect(kept("hash:2")).toEqual(["Saria's Gift"]);
});

test("quotes keep a value's words together, and - leaves out", () => {
  expect(kept('holds:"fairy ocarina"')).toEqual(["Mido's Chest"]);
  expect(kept('holds:"ocarina fairy"')).toEqual([]);
  expect(kept("-holds:ocarina")).toEqual(["Saria's Gift"]);
  expect(kept("-mido")).toEqual(["Saria's Gift"]);
});

test("a tag still being typed keeps everything, an unknown one is words", () => {
  expect(kept("holds:")).toEqual(["Mido's Chest", "Saria's Gift"]);
  expect(kept("nope:mido")).toEqual([]);
});

test("out of dev mode tags are plain words, so nothing spoils", () => {
  expect(kept("holds:ocarina", false)).toEqual([]);
  expect(kept("mido", false)).toEqual(["Mido's Chest"]);
});
