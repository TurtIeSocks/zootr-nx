import { expect, test } from "vitest";
import type { Choice, Requires, SettingDef } from "@/bindings";
import type { Settings } from "@/lib/config";
import {
  allPatch,
  keptPicks,
  type LastPicks,
  nonePatch,
  setToggles,
  tally,
  wouldAll,
  wouldNone,
} from "@/lib/section";
import { type Patch, patched } from "@/lib/settings";
import { toggleDef as def } from "@/test/fixtures";

const needs = (id: string, over: Partial<Requires> = {}): Requires => ({
  id,
  holds: null,
  not: null,
  is: null,
  ...over,
});

/** A choice `id` of `options`, the first its default, All's pick `all`. */
const choice = (
  id: string,
  options: string[],
  all: string | null,
  over: Partial<SettingDef> = {},
  waiting: Record<string, Requires[]> = {},
): SettingDef =>
  def(id, {
    kind: {
      type: "choice",
      default: options[0] ?? "",
      off: null,
      options: options.map(
        (o): Choice => ({
          id: o,
          label: o,
          forces: [],
          starts: [],
          requires: waiting[o] ?? [],
          archipelago: { ap: "offered" },
        }),
      ),
    },
    all,
    ...over,
  });

const number = (id: string, vanilla: number, all: number | null) =>
  def(id, {
    kind: { type: "number", default: vanilla, min: 1, max: 10, step: 1 },
    all,
  });

/** Presses All and None over a section, remembering as the app does. */
const player = (defs: SettingDef[], settings: Settings = {}) => {
  const state = { settings, picks: {} as LastPicks };
  const section = () => ({ defs, schema: defs, ...state });
  const save = (patch: Patch) => {
    state.picks = keptPicks(state.picks, defs, state.settings, patch);
    state.settings = patched(state.settings, patch);
    return state.settings;
  };
  return {
    save,
    all: () => save(allPatch(section())),
    none: () => save(nonePatch(section())),
    would: () => [wouldAll(section()), wouldNone(section())],
    count: () => tally(defs, state.settings, defs),
  };
};

/** A parent `s0` with two children, and a toggle of its own. */
const family = [
  def("s0"),
  def("s1", { parent: "s0" }),
  def("s2", { parent: "s0" }),
  def("s3"),
];

test("all on leaves a child to its parent in the same list", () => {
  const all = (settings: Settings, defs = family) =>
    setToggles(defs, family, settings, true);
  expect(all({})).toEqual({ s0: true, s3: true });
  expect(all({ s1: true, s2: true, s3: true })).toEqual({ s0: true });
  expect(all({ s0: true, s3: true })).toEqual({});
  // Its parent sits in another list: each child is turned on itself.
  expect(all({}, family.slice(1))).toEqual({ s1: true, s2: true, s3: true });
});

test("all off turns off a parent and each child on under it", () => {
  const none = (settings: Settings, defs = family) =>
    setToggles(defs, family, settings, false);
  expect(none({ s0: true, s1: true, s3: true })).toEqual({
    s0: false,
    s1: false,
    s3: false,
  });
  expect(none({ s2: true })).toEqual({ s2: false });
  expect(none({})).toEqual({});
  // A parent in another list keeps its children on: they're left alone.
  expect(none({ s0: true, s1: true }, family.slice(1))).toEqual({});
});

const maps = choice("maps", ["vanilla", "own", "anywhere"], "anywhere");
const cuccos = number("cuccos", 7, 1);
const mode = choice("mode", ["balanced", "fixed"], null);

test("the count takes every row that shows, and one that waits is off", () => {
  const defs = [
    def("open"),
    maps,
    cuccos,
    // Waits on this section, so it hides.
    def("hidden", { requires: [needs("open")] }),
    // Waits on another, so it shows greyed.
    def("greyed", { requires: [needs("chests")] }),
  ];
  const schema = [...defs, def("chests", { section: "Elsewhere" })];
  const count = (settings: Settings) => tally(defs, settings, schema);
  expect(count({})).toBe("0 of 4 on");
  expect(count({ maps: "own", cuccos: 3, greyed: true })).toBe("2 of 4 on");
  expect(count({ greyed: true, chests: true })).toBe("1 of 4 on");
  expect(count({ open: true, hidden: true })).toBe("2 of 5 on");
});

test("a checklist counts its checked boxes, whatever it waits on", () => {
  const on = { type: "toggle" as const, default: true };
  const waits = { list: true, requires: [needs("enemies")] };
  const kinds = [def("a", { ...waits, kind: on }), def("b", waits)];
  const schema = [...kinds, def("enemies", { section: "Elsewhere" })];
  expect(tally(kinds, {}, schema)).toBe("1 of 2 on");
});

test("a pick that waits plays as the default, and counts as off", () => {
  const own = { own: [needs("chests")] };
  const keys = choice("keys", ["vanilla", "own"], null, {}, own);
  const schema = [keys, def("chests")];
  expect(tally([keys], { keys: "own" }, schema)).toBe("0 of 1 on");
  expect(tally([keys], { keys: "own", chests: true }, schema)).toBe(
    "1 of 1 on",
  );
});

test("None turns toggles off and puts the rest at its default", () => {
  const goal = def("goal", { kind: { type: "goal", default: "6 of all" } });
  const on = def("kinds", { kind: { type: "toggle", default: true } });
  const p = player([def("open"), on, maps, cuccos, goal], {
    open: true,
    maps: "own",
    cuccos: 1,
    goal: "2 of any",
  });
  // A number's default is what the original game has.
  expect(p.none()).toEqual({ open: false, kinds: false });
  expect(p.count()).toBe("0 of 5 on");
  expect(p.would()).toEqual([true, false]);
});

test("All fills what's at its default and leaves what's picked", () => {
  const p = player([def("open"), maps, cuccos, mode], { cuccos: 4 });
  const filled = { open: true, maps: "anywhere", cuccos: 4 };
  expect(p.all()).toEqual(filled);
  // Nothing left to fill: the player's own pick and ours swap.
  expect(p.all()).toEqual({ ...filled, cuccos: 1 });
  expect(p.all()).toEqual(filled);
});

test("All turns a toggle on before it swaps any pick", () => {
  const p = player([def("open"), maps], { maps: "own" });
  expect(p.all()).toEqual({ open: true, maps: "own" });
  expect(p.all()).toEqual({ open: true, maps: "anywhere" });
});

test("All after None brings the player's last picks back", () => {
  const p = player([maps, cuccos, mode], { maps: "own", mode: "fixed" });
  p.none();
  // The mode has no pick of ours, so only the player's own comes back.
  expect(p.all()).toEqual({ maps: "own", cuccos: 1, mode: "fixed" });
  expect(p.all()).toEqual({ maps: "anywhere", cuccos: 1, mode: "fixed" });
});

test("All has nothing to do at our picks with none of the player's own", () => {
  const p = player([def("open"), maps, mode]);
  p.all();
  expect(p.would()).toEqual([false, true]);
  // A setting with no pick of ours and no last one leaves All nothing.
  expect(player([mode]).would()).toEqual([false, false]);
});

test("All brings back a row and an option that waited on another", () => {
  const rings = choice("rings", ["off", "on"], "off", {
    requires: [needs("keys", { not: "vanilla" })],
  });
  const boss = choice(
    "boss",
    ["vanilla", "anywhere", "ring"],
    "anywhere",
    {},
    { ring: [needs("rings", { is: "on" })] },
  );
  const keys = choice("keys", ["vanilla", "own", "anywhere"], "anywhere");
  // The boss keys come first, so their ring waits on rows after them.
  const own = { boss: "ring", keys: "own", rings: "on" };
  const ours = { boss: "anywhere", keys: "anywhere", rings: "off" };
  const p = player([boss, keys, rings], own);
  expect(p.none()).toEqual({});
  expect(p.all()).toEqual(own);
  expect(p.all()).toEqual(ours);
  expect(p.all()).toEqual(own);
});

test("a last pick the setting no longer has is passed over", () => {
  const defs = [maps, cuccos];
  const picks = { maps: "gone", cuccos: 40 };
  const section = { defs, schema: defs, settings: {}, picks };
  expect(allPatch(section)).toEqual({ maps: "anywhere", cuccos: 1 });
});

test("a pick another setting forces is left alone", () => {
  const forcing = choice("age", ["child", "adult"], null, {
    section: "Elsewhere",
  });
  if (forcing.kind.type === "choice") {
    for (const o of forcing.kind.options) o.forces = ["maps=own"];
  }
  const section = {
    defs: [maps],
    schema: [forcing, maps],
    settings: { maps: "own" },
    picks: {},
  };
  expect([allPatch(section), nonePatch(section)]).toEqual([{}, {}]);
});

test("a replaced pick is kept unless it's the default or ours", () => {
  const defs = [def("open"), maps, cuccos];
  const kept = (before: Settings, patch: Patch) =>
    keptPicks({ maps: "own" }, defs, before, patch);
  expect(kept({ cuccos: 4 }, { cuccos: undefined })).toEqual({
    maps: "own",
    cuccos: 4,
  });
  const same = [
    kept({ maps: "anywhere", cuccos: 7 }, { maps: "vanilla", cuccos: 2 }),
    kept({ cuccos: 4 }, { cuccos: 4 }),
    kept({ open: true }, { open: false }),
  ];
  for (const picks of same) expect(picks).toEqual({ maps: "own" });
});
