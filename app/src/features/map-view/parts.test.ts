import { expect, test } from "vitest";
import type { MapPart } from "@/bindings";
import { field, keep } from "@/features/map-view/fixture";
import { partsOf } from "@/features/map-view/parts";

const part = (
  area: string,
  map: string,
  room: number | null = null,
): MapPart => ({
  area,
  map,
  room,
  label: `${map} ${room}`,
  landings: [
    { place: `${map}/FakeGate`, beside: null, spot: "auto", label: "FakeGate" },
  ],
});

test("an area's parts: its map at the age shown first, then the other age's", () => {
  const parts = [
    part("FakeField", "FakeField_Adult_Alternative"),
    part("FakeField", "FakeField_Child"),
    part("FakeField", "FakeField_Adult"),
    part("FakeOther", "FakeOther_Child"),
  ];
  const both = field({ maps: ["FakeField_Child", "FakeField_Adult"] });
  expect(partsOf(parts, both, 0).map((p) => p.map)).toEqual([
    "FakeField_Child",
    "FakeField_Adult",
    "FakeField_Adult_Alternative",
  ]);
  expect(partsOf(parts, both, 1).map((p) => p.map)).toEqual([
    "FakeField_Adult",
    "FakeField_Adult_Alternative",
    "FakeField_Child",
  ]);
});

test("a dungeon's parts: its whole map, then its rooms by number", () => {
  const parts = [
    part("FakeKeep", "FakeKeep", 10),
    part("FakeKeep", "FakeKeep", 2),
    part("FakeKeep", "FakeKeep"),
  ];
  expect(partsOf(parts, keep(), 1).map((p) => p.room)).toEqual([null, 2, 10]);
});
