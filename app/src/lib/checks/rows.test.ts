import { expect, test } from "vitest";
import {
  areas,
  type Filter,
  flip,
  hintText,
  isDone,
  itemSeen,
  type KnownFilter,
  lookOf,
  markKnown,
  nameOf,
  rehint,
  standingLabel,
  tally,
  update,
} from "@/lib/checks/rows";
import { row } from "@/routes/checks/fixture";

const rows = [
  row("1", "Kokiri Forest", "Blue Rupee chest", { checked: true }),
  row("2", "Deku Tree", "Map chest"),
  row("3", "Kokiri Forest", "Green Rupee chest", { mark: { kind: "Skipped" } }),
  row("4", "Kokiri Forest", "Kokiri Sword chest"),
];

test("groups by area with counts over the whole area", () => {
  const got = areas(rows, "", "all");
  expect(got.map((a) => [a.name, a.done, a.total])).toEqual([
    ["Deku Tree", 0, 1],
    ["Kokiri Forest", 2, 3],
  ]);
  expect(got[1]?.rows.map((r) => r.spot.hash)).toEqual(["1", "3", "4"]);
});

test("searching and filtering keep the counts", () => {
  const forest = areas(rows, "", "remaining");
  expect(forest[1]?.rows.map((r) => r.spot.hash)).toEqual(["4"]);
  expect(forest[1]?.done).toBe(2);
  expect(areas(rows, "sword", "all").map((a) => a.name)).toEqual([
    "Kokiri Forest",
  ]);
  expect(areas(rows, "deku", "all")[0]?.rows).toHaveLength(1);
});

test("the marked filter shows only rows with a mark", () => {
  const got = areas(rows, "", "marked");
  expect(got.map((a) => a.name)).toEqual(["Kokiri Forest"]);
  expect(got[0]?.rows.map((r) => r.spot.hash)).toEqual(["3"]);
});

test("the have filter shows what Link has, ticked or got by hand, not skipped", () => {
  const got = areas(
    [
      ...rows,
      row("5", "Deku Tree", "Compass chest", { mark: { kind: "Got" } }),
    ],
    "",
    "have",
  );
  expect(got.flatMap((a) => a.rows.map((r) => r.spot.hash))).toEqual([
    "5",
    "1",
  ]);
});

test("a skipped check counts as done", () => {
  expect(rows.map(isDone)).toEqual([true, false, true, false]);
});

test("update changes only the spot's row", () => {
  const got = update(rows, "2", { checked: true });
  expect(got[1]?.checked).toBe(true);
  expect(got[0]).toBe(rows[0]);
});

test("a label wins over the place, and the place over what it held", () => {
  const placed = row("5", "Kokiri Forest", "Blue Rupee");
  expect(nameOf(placed)).toBe("Blue Rupee");
  placed.spot.place = "Mido's House Back Left";
  expect(nameOf(placed)).toBe("Mido's House Back Left");
  placed.label = "by the bed";
  expect(nameOf(placed)).toBe("by the bed");
});

const hint = (hash: string) => ({ hash, item: "Hookshot", player: "Zelda" });

test("a room check ticks its row, says so, and drops its hint", () => {
  const hinted = update(rows, "4", { hint: hint("4") });
  const room = { hash: "4", checked: true, by: "Room", ticked: 9 } as const;
  const got = flip(hinted, room);
  expect(got[3]).toMatchObject({ checked: true, by: "Room", hint: null });
  const game = flip(rows, { hash: "2", checked: true, by: null, ticked: 9 });
  expect(game[1]).toMatchObject({ checked: true, by: null, ticked: 9 });
});

test("a check got by hand says so, and unticking drops who and when", () => {
  const got = flip(rows, { hash: "1", checked: true, by: "Hand", ticked: 9 });
  expect(got[0]).toMatchObject({ checked: true, by: "Hand", ticked: 9 });
  const back = flip(got, { hash: "1", checked: false, by: null, ticked: null });
  expect(back[0]).toMatchObject({ checked: false, by: null, ticked: null });
});

test("a check the game takes over loses its tag and keeps its time", () => {
  const got = flip(rows, { hash: "1", checked: true, by: "Hand", ticked: 9 });
  const game = flip(got, { hash: "1", checked: true, by: null, ticked: null });
  expect(game[0]).toMatchObject({ checked: true, by: null, ticked: 9 });
});

test("hints take the whole list, never on a done row", () => {
  const got = rehint(rows, [hint("1"), hint("2")]);
  expect(got.map((r) => r.hint?.hash ?? null)).toEqual([null, "2", null, null]);
  expect(rehint(got, [])[1]?.hint).toBeNull();
  expect(hintText(hint("2"))).toBe("Hinted: Hookshot for Zelda");
});

test("an excluded check stays listed and ticks, but leaves the area's counts", () => {
  const listed = [
    ...rows,
    row("5", "Kokiri Forest", "Fake Pot", {
      checked: true,
      status: "in_logic",
      spot: { ...row("5", "Kokiri Forest", "Fake Pot").spot, excluded: true },
    }),
    row("6", "Kokiri Forest", "Fake Crate", {
      status: "in_logic",
      spot: { ...row("6", "Kokiri Forest", "Fake Crate").spot, excluded: true },
    }),
  ];
  const forest = areas(listed, "", "all")[1];
  expect(forest?.rows.map((r) => r.spot.hash)).toEqual([
    "1",
    "6",
    "5",
    "3",
    "4",
  ]);
  expect([forest?.done, forest?.total]).toEqual([2, 3]);
  expect(forest?.counts.in_logic).toBeUndefined();
});

test("markKnown marks the named spots and keeps the rest", () => {
  const got = markKnown(rows, ["2", "4"]);
  expect(got.map((r) => r.known)).toEqual([false, true, false, true]);
  // Marking an already-known spot again keeps the same row, so it doesn't redraw.
  expect(markKnown(got, ["2"])[1]).toBe(got[1]);
  // An older save loaded knows fewer.
  expect(markKnown(got, ["4"]).map((r) => r.known)).toEqual([
    false,
    false,
    false,
    true,
  ]);
});

test("a known check names its item, and a trap what it passes for until its get", () => {
  const open = row("1", "Kokiri Forest", "Pot");
  const trap = {
    ...open,
    spot: {
      ...open.spot,
      item_name: "Ice Trap (as Hookshot)",
      passes_for: "Hookshot",
    },
  };
  expect(itemSeen(open)).toBeNull();
  expect(itemSeen({ ...open, known: true })).toBe("Item in Pot");
  expect(itemSeen({ ...trap, known: true })).toBe("Hookshot");
  expect(itemSeen({ ...trap, known: true, checked: true })).toBe(
    "Ice Trap (as Hookshot)",
  );
});

test("a skipped check looks skipped, whatever logic says, until it's ticked", () => {
  const skipped = row("1", "Kokiri Forest", "Pot", {
    mark: { kind: "Skipped" },
    status: "in_logic",
  });
  expect(lookOf(skipped)).toBe("skipped");
  expect(standingLabel(skipped)).toBe("Skipped, Available");
  expect(standingLabel({ ...skipped, status: "unknown" })).toBe("Skipped");
  const ticked = { ...skipped, checked: true };
  expect([lookOf(ticked), standingLabel(ticked)]).toEqual(["done", "Done"]);
  expect(lookOf({ ...skipped, mark: null })).toBe("in_logic");
});

test("a tally counts each look, and the known ones whatever their look", () => {
  const all = [
    row("1", "Fake Hall", "Open", { status: "in_logic", known: true }),
    row("2", "Fake Hall", "Open too", { status: "in_logic" }),
    // A skipped one counts as skipped, not as available.
    row("3", "Fake Hall", "Set aside", {
      status: "in_logic",
      mark: { kind: "Skipped" },
      known: true,
    }),
    // Link has it, so it isn't waiting.
    row("4", "Fake Hall", "Got", { checked: true, known: true }),
  ];
  expect(tally(all)).toEqual({ in_logic: 2, skipped: 1, done: 1, known: 2 });
});

test("the known filter narrows the list and composes with the picker", () => {
  const known = markKnown(rows, ["1", "4"]);
  const kept = (filter: Filter, by: KnownFilter) =>
    areas(known, "", filter, by).flatMap((a) => a.rows.map((r) => r.spot.hash));
  // Row 1 was known too, but Link has it now, so it's no longer waiting.
  expect(kept("all", "only")).toEqual(["4"]);
  expect(kept("have", "only")).toEqual([]);
  expect(kept("all", "hide").sort()).toEqual(["1", "2", "3"]);
});
