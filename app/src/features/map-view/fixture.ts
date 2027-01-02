import type { Area, Floor, HintPin, MapShown, MapState, Pin } from "@/bindings";

/** A floor for tests, drawn one way. */
export const floor = (label: string, layers: string[]): Floor => ({
  label,
  layers,
  variants: [{ water: null, state: null, layers }],
});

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
  host: null,
  door: null,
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
  host: null,
  door: null,
});

/** Fake Field's grotto's room plan for tests: its floor past the field's
 * frame, its mouth (its badge) inside it, on the child map alone. */
export const room = (): Area =>
  field({
    name: "FakeField_Child#c",
    label: "Fake Field grotto",
    pictures: ["Room_FakeField_Child_c", "Room_FakeField_Child_c"],
    frame: [140, 80, 20, 20],
    world: null,
    plan: true,
    dungeon: true,
    host: "FakeField",
    door: [40, 0, 40],
  });

/** A map with the field, its grotto's room plan and the keep: a check on
 * the field, and two in the grotto, one standing under the field's
 * frame. */
export const roomed = (): MapState =>
  state({
    areas: [field(), room(), keep()],
    floors: {
      ...state().floors,
      Room_FakeField_Child_c: [floor("1F", ["Room_1F"])],
    },
    pins: [
      pin("1", "FakeField_Child", 10, 10),
      pin("5", "FakeField_Child", 20, 20, "1F", room().name),
      pin("6", "FakeField_Child", 150, 90, "1F", room().name),
    ],
  });

export const pin = (
  hash: string,
  map: string,
  x: number,
  z: number,
  floor: string | null = null,
  room: string | null = null,
  stands_in: string | null = null,
): Pin => ({
  hash,
  map,
  at: [x, 0, z],
  floor,
  room,
  stands_in,
});

/** A gossip stone for tests, in Fake Field's child map. */
export const hintPin = (name: string, x: number, z: number): HintPin => ({
  name,
  map: "FakeField_Child",
  area: "FakeField",
  at: [x, 0, z],
  floor: null,
  room: null,
});

/** A map with the field and the keep, and a pin in each. */
export const state = (patch: Partial<MapState> = {}): MapState => ({
  id: 7,
  areas: [field(), keep()],
  floors: {
    FakeKeep: [
      floor("B1", ["FakeKeep_B1_Main"]),
      floor("1F", ["FakeKeep_1F_Main"]),
    ],
  },
  doors: [],
  links: [],
  pins: [
    pin("1", "FakeField_Child", 10, 10),
    pin("2", "FakeField_Child", 50, 50),
    pin("3", "FakeField_Child", 500, 10),
    pin("4", "FakeKeep", 5, 5, "B1"),
  ],
  hints: [],
  dogs: [],
  refilled: false,
  thaws: {},
  ...patch,
});

/** A new file's state for a child, as the 3D map shows it. */
export const mapShown = (patch: Partial<MapShown> = {}): MapShown => ({
  child: true,
  water: null,
  states: {},
  at: null,
  after: false,
  refilled: false,
  ...patch,
});
