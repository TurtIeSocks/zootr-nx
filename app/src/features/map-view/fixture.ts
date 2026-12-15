import type { Area, MapState, Pin, StonePin } from "@/bindings";

/** An area for tests: a child-only field 100 m by 72 m from the origin. */
export const field = (patch: Partial<Area> = {}): Area => ({
  name: "FakeField",
  label: "Fake Field",
  maps: ["FakeField_Child", null],
  pictures: ["FakeField_Child_00", "FakeField_Adult_00"],
  frame: [0, 0, 100, 72],
  world: [0.5, 0.5],
  plan: false,
  dungeon: false,
  ...patch,
});

/** A dungeon for tests, with two drawn floors. */
export const keep = (): Area => ({
  name: "FakeKeep",
  label: "Fake Keep",
  maps: ["FakeKeep", "FakeKeep"],
  pictures: ["FakeKeep", "FakeKeep"],
  frame: [0, 0, 50, 36],
  world: [0.2, 0.2],
  plan: false,
  dungeon: true,
});

export const pin = (
  hash: string,
  map: string,
  x: number,
  z: number,
  floor: string | null = null,
  grotto: string | null = null,
): Pin => ({
  hash,
  map,
  at: [x, 0, z],
  floor,
  grotto,
});

/** A gossip stone for tests, in Fake Field's child map. */
export const stonePin = (name: string, x: number, z: number): StonePin => ({
  name,
  map: "FakeField_Child",
  area: "FakeField",
  at: [x, 0, z],
  floor: null,
  grotto: null,
});

/** A map with the field and the keep, and a pin in each. */
export const state = (patch: Partial<MapState> = {}): MapState => ({
  id: 7,
  areas: [field(), keep()],
  floors: {
    FakeKeep: [
      { label: "B1", layers: ["FakeKeep_B1_Main"] },
      { label: "1F", layers: ["FakeKeep_1F_Main"] },
    ],
  },
  doors: [],
  grottos: [],
  links: [],
  pins: [
    pin("1", "FakeField_Child", 10, 10),
    pin("2", "FakeField_Child", 50, 50),
    pin("3", "FakeField_Child", 500, 10),
    pin("4", "FakeKeep", 5, 5, "B1"),
  ],
  stones: [],
  ...patch,
});
