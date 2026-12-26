import { expect, test } from "vitest";
import type { Choice, SettingDef } from "@/bindings";
import type { Settings } from "@/lib/config";
import { rollPatch, rollSettings, undoPatch } from "@/lib/randomize";
import { isOn, patched, unmet } from "@/lib/settings";
import { sameSettings, undoable } from "@/stores/roll-undo";
import { toggleDef } from "@/test/fixtures";

const LOGIC = "Logic & Access";
const SHUFFLES = "Shuffles";

const def = (id: string, over: Partial<SettingDef> = {}) =>
  toggleDef(id, { group: SHUFFLES, ...over });

const opt = (id: string, over: Partial<Choice> = {}): Choice => ({
  id,
  label: id,
  forces: [],
  starts: [],
  requires: [],
  archipelago: { ap: "offered" },
  ...over,
});

const choice = (
  id: string,
  options: Choice[],
  over: Partial<SettingDef> = {},
) =>
  def(id, {
    kind: { type: "choice", default: options[0]?.id ?? "", options, off: null },
    ...over,
  });

const number = (id: string, over: Partial<SettingDef> = {}) =>
  def(id, {
    kind: { type: "number", default: 1, min: 0, max: 10, step: 2 },
    ...over,
  });

/** A small deterministic source, so a run of rolls is repeatable. */
const seeded = (seed: number) => {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};

const roll = (
  schema: SettingDef[],
  settings: Settings = {},
  over: Partial<Parameters<typeof rollPatch>[0]> = {},
) =>
  rollSettings({
    schema,
    settings,
    random: seeded(7),
    target: "seed",
    experimental: false,
    ...over,
  });

const grid = def("grid", {
  group: "Inventory",
  kind: { type: "inventory", default: {} },
});

test("scope: only logic and shuffles roll", () => {
  const schema = [
    def("shuffle"),
    def("logic", { group: LOGIC }),
    def("comfort", { group: "Enhancements" }),
    def("trick", { group: "Pro" }),
    def("trick-place", { group: "Pro", parent: "trick" }),
    def("trick-other", { group: "Pro", parent: "trick" }),
    grid,
  ];
  const settings: Settings = {
    comfort: true,
    trick: false,
    "trick-place": true,
    grid: { sword: 1 },
    plando: "x",
    exclude: ["a"],
    app_only: true,
  };
  for (let i = 1; i < 30; i++) {
    const out = roll(schema, settings, { random: seeded(i) });
    for (const id of Object.keys(settings))
      expect(out[id]).toEqual(settings[id]);
    expect(out).not.toHaveProperty("trick-other");
  }
});

test("order: a child of an off toggle is not set, and goes back to its default", () => {
  const schema = [
    def("child", {
      requires: [{ id: "parent", not: null, is: null, holds: null }],
    }),
    def("parent"),
  ];
  for (let i = 1; i < 40; i++) {
    const out = roll(schema, { child: true }, { random: seeded(i) });
    if (!isOn(schema[1] as SettingDef, out, schema)) {
      expect(out.child).toBeUndefined();
    }
    if (isOn(schema[1] as SettingDef, out, schema)) {
      expect(unmet(schema[0] as SettingDef, out, schema)).toBeUndefined();
    }
  }
});

test("order: a child under an off parent holds nothing, an on parent may roll it", () => {
  const schema = [
    def("child", {
      requires: [{ id: "parent", not: null, is: null, holds: null }],
    }),
    def("parent"),
  ];
  const seen = new Set<string>();
  for (let i = 1; i < 60; i++) {
    const out = roll(schema, {}, { random: seeded(i) });
    seen.add(`${out.parent ?? false}/${out.child ?? false}`);
  }
  expect(seen.has("false/true")).toBe(false);
  expect(seen.has("true/true")).toBe(true);
});

test("forced: a toggle a parent turns on or a pick forces keeps its value", () => {
  const schema = [
    choice("mode", [opt("a"), opt("b", { forces: ["pinned", "level=hi"] })]),
    def("pinned"),
    choice("level", [opt("lo"), opt("hi")]),
  ];
  let forced = 0;
  for (let i = 1; i < 60; i++) {
    const out = roll(
      schema,
      { pinned: false, level: "lo" },
      { random: seeded(i) },
    );
    if (out.mode === "b") {
      forced++;
      expect(out.pinned).toBe(false);
      expect(out.level).toBe("lo");
      expect(isOn(schema[1] as SettingDef, out, schema)).toBe(true);
    }
  }
  expect(forced).toBeGreaterThan(0);
});

test("forced: a forcing pick rolls before what it forces", () => {
  // The forced toggle sits first in the schema.
  const schema = [
    def("pinned"),
    choice("mode", [opt("a"), opt("b", { forces: ["pinned"] })]),
  ];
  for (let i = 1; i < 60; i++) {
    const out = roll(schema, {}, { random: seeded(i) });
    if (out.mode === "b") expect(out.pinned).toBeUndefined();
  }
});

test("ranges: choices, numbers and experimental", () => {
  const schema = [
    choice("pick", [opt("a"), opt("b"), opt("c")]),
    number("count"),
    def("lab", { experimental: true }),
  ];
  const hidden = new Set<unknown>();
  for (let i = 1; i < 60; i++) {
    const out = roll(schema, {}, { random: seeded(i) });
    expect(["a", "b", "c"]).toContain(out.pick ?? "a");
    const n = (out.count ?? 1) as number;
    expect(n % 2).toBe(n === 1 ? 1 : 0);
    expect(n).toBeGreaterThanOrEqual(0);
    expect(n).toBeLessThanOrEqual(10);
    hidden.add(out.lab);
    expect(out.lab).toBeUndefined();
  }
  const shown = new Set<unknown>();
  for (let i = 1; i < 60; i++) {
    shown.add(roll(schema, {}, { random: seeded(i), experimental: true }).lab);
  }
  expect(shown.has(true)).toBe(true);
});

test("spread: toggles read on and off and choices reach every option", () => {
  const schema = [def("t"), choice("c", [opt("a"), opt("b"), opt("c")])];
  const t = new Set<boolean>();
  const c = new Set<string>();
  for (let i = 1; i < 80; i++) {
    const out = roll(schema, {}, { random: seeded(i) });
    t.add(isOn(schema[0] as SettingDef, out, schema));
    c.add((out.c as string | undefined) ?? "a");
  }
  expect([...t].sort()).toEqual([false, true]);
  expect([...c].sort()).toEqual(["a", "b", "c"]);
});

test("ap: only offered settings change, and only offered options are picked", () => {
  const schema = [
    def("yes"),
    def("no", { archipelago: { ap: "later", why: "soon" } }),
    def("pinned", { archipelago: { ap: "always-on", why: "w" } }),
    choice("c", [
      opt("a"),
      opt("b"),
      opt("x", { archipelago: { ap: "never", why: "w" } }),
    ]),
  ];
  const start: Settings = { no: true, pinned: false };
  const seen = new Set<unknown>();
  for (let i = 1; i < 60; i++) {
    const out = roll(schema, start, {
      random: seeded(i),
      target: "archipelago",
    });
    expect(out.no).toBe(true);
    expect(out.pinned).toBe(false);
    expect(out.c).not.toBe("x");
    seen.add(out.yes);
  }
  expect(seen.size).toBe(2);
  const seed = new Set<unknown>();
  for (let i = 1; i < 80; i++)
    seed.add(roll(schema, start, { random: seeded(i) }).c);
  expect(seed.has("x")).toBe(true);
});

test("undo: restores the draft exactly, and a later edit clears it", () => {
  const schema = [def("t"), choice("c", [opt("a"), opt("b")]), number("n")];
  const before: Settings = { t: true, c: "b", other: 5 };
  const patch = rollPatch({
    schema,
    settings: before,
    random: seeded(3),
    target: "seed",
    experimental: false,
  });
  const after = patched(before, patch);
  expect(patched(after, undoPatch(before, patch))).toEqual(before);
  const snapshot = { run: null, before: undoPatch(before, patch), after };
  expect(undoable(snapshot, null, after)).toBe(snapshot);
  expect(undoable(snapshot, null, { ...after, t: !after.t })).toBeNull();
  expect(undoable(snapshot, "run-1", after)).toBeNull();
  expect(sameSettings(after, { ...after })).toBe(true);
});

test("code: a rolled draft survives a JSON round trip", () => {
  const schema = [def("t"), choice("c", [opt("a"), opt("b")]), number("n")];
  for (let i = 1; i < 20; i++) {
    const out = roll(schema, {}, { random: seeded(i) });
    expect(JSON.parse(JSON.stringify(out))).toEqual(out);
  }
});
