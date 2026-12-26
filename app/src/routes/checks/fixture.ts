import type { ChecksState, Row } from "@/bindings";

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

/** What the backend says of seed 7's checks for tests, with nothing in it
 * unless `patch` says. */
export const emptyState = (patch: Partial<ChecksState> = {}): ChecksState => ({
  id: 7,
  rows: [],
  unshuffled: [],
  doors: [],
  start: [],
  stones: [],
  elsewhere: [],
  unreached: [[], []],
  ...patch,
});
