import { expect, test } from "vitest";
import type { PlandoCheck } from "@/bindings";
import { full } from "@/lib/config";
import { byArea, exclude, filtered, include, listable } from "@/lib/exclude";

const check = (
  name: string | null,
  area: string,
  place: string,
  needs: string | null = null,
): PlandoCheck => ({
  hash: place,
  area,
  place,
  name,
  vanilla: "Green Rupee",
  needs,
});

const CHECKS = [
  check("KF Fake Chest", "Kokiri Forest", "KF Fake Chest"),
  check("KF Fake Pot", "Kokiri Forest", "KF Fake Pot"),
  check("LW Fake Target", "Lost Woods", "LW Fake Target"),
  check("GC Fake Gift", "Goron City", "GC Fake Gift", "npc-gifts"),
  check(null, "Goron City", "Unnamed"),
];

test("only dealt checks with a stable name can be listed", () => {
  expect(listable(CHECKS).map((c) => c.name)).toEqual([
    "KF Fake Chest",
    "KF Fake Pot",
    "LW Fake Target",
  ]);
});

test("checks group by area in the order given", () => {
  const areas = byArea(listable(CHECKS));
  expect(areas.map((a) => [a.area, a.checks.length])).toEqual([
    ["Kokiri Forest", 2],
    ["Lost Woods", 1],
  ]);
});

test("the filter keeps checks holding every word, in any order", () => {
  const all = listable(CHECKS);
  expect(filtered(all, "  ")).toEqual(all);
  expect(filtered(all, "pot kokiri").map((c) => c.name)).toEqual([
    "KF Fake Pot",
  ]);
  expect(filtered(all, "lost").map((c) => c.name)).toEqual(["LW Fake Target"]);
  expect(filtered(all, "nothing")).toEqual([]);
});

test("excluding adds names once, sorted, and including takes them off", () => {
  const config = full({ exclude: ["LW Fake Target"] });
  const added = exclude(["KF Fake Pot", "LW Fake Target", "KF Fake Chest"])(
    config,
  );
  expect(added.exclude).toEqual([
    "KF Fake Chest",
    "KF Fake Pot",
    "LW Fake Target",
  ]);
  const left = include(["KF Fake Chest", "Gone"])({
    ...config,
    exclude: added.exclude ?? [],
  });
  expect(left.exclude).toEqual(["KF Fake Pot", "LW Fake Target"]);
});
