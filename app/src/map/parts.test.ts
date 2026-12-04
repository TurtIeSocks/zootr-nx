import { expect, test } from "vitest";
import { arrivalsIn, spotOf } from "@/map/arrivals";
import { field, keep } from "@/map/fixture";

const PLACES = [
  "FakeField_Adult/FakeGate",
  "FakeField_Adult_Alternative/FakeGate",
  "FakeField_Child/FakeGate",
  "FakeField_Child/FakeBridge",
  "FakeFieldHouse_Child/FakeDoor",
  "FakeKeep/FakeDoor",
];

test("an area's arrivals: its map at the age shown first, then the other age's", () => {
  const both = field({ maps: ["FakeField_Child", "FakeField_Adult"] });
  expect(arrivalsIn(PLACES, both, 0)).toEqual([
    "FakeField_Child/FakeGate",
    "FakeField_Child/FakeBridge",
    "FakeField_Adult/FakeGate",
    "FakeField_Adult_Alternative/FakeGate",
  ]);
  expect(arrivalsIn(PLACES, both, 1)[0]).toBe("FakeField_Adult/FakeGate");
  expect(arrivalsIn(PLACES, field(), 1)).toEqual([
    "FakeField_Child/FakeGate",
    "FakeField_Child/FakeBridge",
  ]);
  expect(arrivalsIn(PLACES, keep(), 0)).toEqual(["FakeKeep/FakeDoor"]);
  expect(spotOf("FakeKeep/FakeDoor")).toBe("FakeDoor");
});
