import type { ChecksState, HintRead, HintSource, Row } from "@/bindings";

/** A row for tests, unchecked and unmarked unless `patch` says. */
export const row = (
  hash: string,
  area: string,
  name: string,
  patch: Partial<Row> = {},
): Row => ({
  spot: {
    hash,
    area,
    holder: "Obj_A",
    vanilla: "Item_A",
    item: "Item_B",
    area_name: area,
    chest_name: name,
    item_name: `Item in ${name}`,
  },
  checked: false,
  known: false,
  tracked: true,
  flag: 1,
  label: null,
  mark: null,
  status: "unknown",
  age: null,
  first: null,
  by: null,
  ticked: null,
  hint: null,
  got: null,
  unshuffled: false,
  ...patch,
});

/** What a hint says for tests: Fake Lake hides Fake Bow, unless `patch`
 * says. */
export const said = (patch: Partial<HintRead> = {}): HintRead => ({
  area: "Fake Lake",
  folder: "FakeLake",
  place: "",
  item: "Fake Bow",
  hash: null,
  way: null,
  ...patch,
});

/** A gossip stone's hint for tests, told in Fake Field and unread unless
 * `patch` says. */
export const hintSource = (patch: Partial<HintSource> = {}): HintSource => ({
  kind: "stone",
  name: "FakeStone_01",
  title: "Gossip stone",
  map: "Fake Field",
  read: false,
  game: false,
  says: null,
  ...patch,
});

/** What the backend says of seed 7's checks for tests, with nothing in it
 * unless `patch` says. */
export const emptyState = (patch: Partial<ChecksState> = {}): ChecksState => ({
  id: 7,
  rows: [],
  unshuffled: [],
  doors: [],
  start: [],
  hints: [],
  elsewhere: [],
  unreached: [[], []],
  ...patch,
});
