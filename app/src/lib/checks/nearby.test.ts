import { expect, test } from "vitest";
import { byNearest, nearText, stirred } from "@/lib/checks/nearby";
import { areas } from "@/lib/checks/rows";
import { row } from "@/routes/checks/fixture";

const rows = [
  row("1", "Fake Woods", "Woods chest"),
  row("2", "Fake Woods", "Woods pot"),
  row("3", "Fake Lake", "Lake chest"),
  row("4", "Fake Lake", "Lake pot", { checked: true }),
  row("5", "Fake Peak", "Peak chest"),
];

test("areas go by their nearest check not done, rows by distance", () => {
  const near = {
    "1": { metres: 90, doors: 2 },
    "2": { metres: 40, doors: 1 },
    "3": { metres: 60, doors: 1 },
    // Done, so it doesn't pull the lake ahead.
    "4": { metres: 1, doors: 0 },
  };
  const got = byNearest(areas(rows, "", "all"), near);
  expect(got.map((a) => a.name)).toEqual([
    "Fake Woods",
    "Fake Lake",
    "Fake Peak",
  ]);
  expect(got[0]?.rows.map((r) => r.spot.hash)).toEqual(["2", "1"]);
  // The done pot is nearer, so it leads its own area's rows.
  expect(got[1]?.rows.map((r) => r.spot.hash)).toEqual(["4", "3"]);
});

test("a row with no distance goes last in its area, by name", () => {
  const got = byNearest(areas(rows, "", "all"), {
    "2": { metres: 5, doors: 0 },
  });
  expect(got[0]?.rows.map((r) => r.spot.hash)).toEqual(["2", "1"]);
  expect(got.slice(1).map((a) => a.name)).toEqual(["Fake Lake", "Fake Peak"]);
});

test("a row says metres in Link's map, doors beyond it", () => {
  expect(nearText({ metres: 12.4, doors: 0 })).toBe("12 m");
  expect(nearText({ metres: 80, doors: 1 })).toBe("1 door");
  expect(nearText({ metres: 140, doors: 2 })).toBe("2 doors");
});

test("Nearest sorts again on a new map or 8 m, not on a step", () => {
  const at = (map: string, x: number) => ({
    map,
    at: [x, 0, 0] as [number, number, number],
    checks: {},
  });
  expect(stirred(null, at("FakeHill", 0))).toBe(true);
  expect(stirred(at("FakeHill", 0), at("FakeHill", 3))).toBe(false);
  expect(stirred(at("FakeHill", 0), at("FakeHill", 9))).toBe(true);
  expect(stirred(at("FakeHill", 0), at("FakeVale", 0))).toBe(true);
});
