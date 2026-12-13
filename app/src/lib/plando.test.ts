import { expect, test } from "vitest";
import type { PlandoOptions } from "@/bindings";
import { type FullConfig, full } from "@/lib/config";
import {
  checkLabels,
  itemLabels,
  load,
  place,
  plandoRows,
  remove,
  saveAs,
  savedAs,
  unplace,
  unsaved,
} from "@/lib/plando";
import { row } from "@/routes/checks/fixture";

const check = (hash: string, area: string, place: string) => ({
  hash,
  area,
  place,
  name: null,
  vanilla: "Green Rupee",
  needs: null,
});

test("labels repeat with a number so each picks one row", () => {
  const checks = checkLabels([
    check("1", "Kokiri Forest", "Mido's House"),
    check("2", "Kokiri Forest", "Mido's House"),
    check("3", "Lost Woods", "Target"),
  ]);
  expect([...checks.keys()]).toEqual([
    "Kokiri Forest: Mido's House",
    "Kokiri Forest: Mido's House (2)",
    "Lost Woods: Target",
  ]);
  expect(checks.get("Kokiri Forest: Mido's House (2)")?.hash).toBe("2");
  const items = itemLabels([
    { actor: "Item_A", name: "Hookshot", levels: [], got: null, section: null },
  ]);
  expect(items.get("Hookshot")?.actor).toBe("Item_A");
});

test("items sharing a name are listed once, by the first", () => {
  const rupee = (actor: string) => ({
    actor,
    name: "Blue Rupee",
    levels: [],
    got: null,
    section: null,
  });
  const items = itemLabels([rupee("Obj_A"), rupee("TBox_A")]);
  expect([...items.keys()]).toEqual(["Blue Rupee"]);
  expect(items.get("Blue Rupee")?.actor).toBe("Obj_A");
});

test("the draft matches a saved plando whatever its key order", () => {
  const c = full({
    place: { 2: "Item_B", 1: "Item_A" },
    plandos: { B: { 1: "Item_A", 2: "Item_B" }, A: {} },
  });
  expect(savedAs(c)).toBe("B");
  expect(unsaved(c)).toBe(false);
  const edited = { ...c, place: { 1: "Item_A" } };
  expect(savedAs(edited)).toBeNull();
  expect(unsaved(edited)).toBe(true);
  const empty = { ...c, place: {} };
  expect(savedAs(empty)).toBeNull();
  expect(unsaved(empty)).toBe(false);
});

test("pins land in the draft, then save, load and drop", () => {
  let c = full({});
  const apply = (change: (c: FullConfig) => Partial<FullConfig>) => {
    c = { ...c, ...change(c) };
  };
  apply(place("7", "Item_A"));
  apply(place("8", "Item_B"));
  apply(unplace("8"));
  expect(c.place).toEqual({ 7: "Item_A" });
  apply(saveAs("A"));
  expect(c.plandos).toEqual({ A: { 7: "Item_A" } });
  apply(place("7", "Item_C"));
  expect(c.plandos.A).toEqual({ 7: "Item_A" });
  apply(load("A"));
  expect(c.place).toEqual({ 7: "Item_A" });
  apply(remove("A"));
  expect(c.plandos).toEqual({});
  expect(c.place).toEqual({ 7: "Item_A" });
});

test("the map's rows draw the draft: pinned with its art, free, or needing a setting", () => {
  const spot = (hash: string) => row(hash, "Fake Field", "Chest").spot;
  const options: PlandoOptions = {
    checks: [
      { ...check("1", "Fake Field", "Pinned"), needs: null },
      { ...check("2", "Fake Field", "Junk"), needs: null },
      { ...check("3", "Fake Field", "Free"), needs: null },
      { ...check("4", "Fake Field", "Gift"), needs: "npc-gifts" },
      { ...check("5", "Fake Field", "Nowhere"), needs: null },
    ],
    items: [
      {
        actor: "Item_A",
        name: "Hookshot",
        levels: [],
        got: { kind: "item", icon: "Hookshot", glyph: "hookshot" },
        section: "Inventory",
      },
      {
        actor: "Item_B",
        name: "Red Rupee",
        levels: [],
        got: null,
        section: null,
      },
    ],
    outside: [],
    error: null,
  };
  const rows = plandoRows(["1", "2", "3", "4"].map(spot), options, {
    1: "Item_A",
    2: "Item_B",
  });
  const by = (hash: string) => rows.find((r) => r.spot.hash === hash);
  expect(rows.map((r) => r.spot.hash)).toEqual(["1", "2", "3", "4"]);
  expect(by("1")).toMatchObject({
    status: "done",
    label: "Pinned",
    got: { kind: "item", icon: "Hookshot" },
    spot: { item: "Item_A", item_name: "Hookshot" },
  });
  expect(by("2")).toMatchObject({ status: "done", got: null });
  expect(by("3")).toMatchObject({ status: "in_logic", got: null });
  expect(by("4")).toMatchObject({ status: "unknown" });
});
