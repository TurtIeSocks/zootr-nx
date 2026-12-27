import { expect, test } from "vitest";
import type { Choice, SettingDef } from "@/bindings";
import type { Settings } from "@/lib/config";
import {
  affects,
  chosen,
  controlFor,
  defaults,
  forcedPick,
  forcer,
  goalOf,
  isChanged,
  isOn,
  listLabel,
  markedChips,
  numberOf,
  patched,
  played,
  RANDOMIZER,
  randomized,
  rowLabel,
  setToggles,
  settingsChanges,
  startForcers,
  startGivers,
  startOf,
  summary,
  summaryParts,
  tucked,
  unmet,
  waitingPicks,
  withForced,
} from "@/lib/settings";
import { toggleDef } from "@/test/fixtures";

/** A toggle `id`, off unless `over` says otherwise, labelled in capitals. */
const def = (id: string, over: Partial<SettingDef> = {}) =>
  toggleDef(id, { label: id.toUpperCase(), ...over });

/** A choice's option, forcing and starting nothing unless `over` says. */
const opt = (
  id: string,
  label: string,
  over: Partial<Choice> = {},
): Choice => ({
  id,
  label,
  forces: [],
  starts: [],
  requires: [],
  archipelago: { ap: "offered" },
  ...over,
});

/** A choice `id` of `options`, the first its default. */
const choice = (
  id: string,
  options: Choice[],
  over: Partial<SettingDef> = {},
): SettingDef =>
  def(id, {
    kind: {
      type: "choice",
      default: options[0]?.id ?? "",
      options,
      off: null,
    },
    ...over,
  });

/** A choice of `labels`, `off` the id of its base game pick if any. */
const kindOf = (labels: string[], off: string | null = null) => {
  const options = labels.map((l) => opt(l.toLowerCase(), l));
  return {
    type: "choice" as const,
    default: options[0]?.id ?? "",
    options,
    off,
  };
};

test("two options with a base game one are a switch", () => {
  expect(controlFor(kindOf(["All six", "Done"], "all six"))).toBe("switch");
  expect(controlFor(kindOf(["Closed", "Open"], "closed"))).toBe("switch");
  // A long label doesn't make it a select: the switch is the change.
  expect(controlFor(kindOf(["Vanilla", "A very long change"], "vanilla"))).toBe(
    "switch",
  );
});

test("two or three short peers, neither the base game, sit side by side", () => {
  expect(controlFor(kindOf(["Glitchless", "No logic"]))).toBe("segmented");
  expect(controlFor(kindOf(["Child", "Adult", "Random"]))).toBe("segmented");
});

test("anything else is a select", () => {
  // Four or more.
  expect(controlFor(kindOf(["A", "B", "C", "D"]))).toBe("select");
  // A label over 14 characters.
  expect(controlFor(kindOf(["Vanilla", "Matches contents"]))).toBe("select");
  expect(controlFor(kindOf(["Start", "Own dungeon", "Matches contents"]))).toBe(
    "select",
  );
  // Three with a base game one: not peers, not a switch.
  expect(controlFor(kindOf(["Off", "Always", "After"], "off"))).toBe("select");
});

test("a switch choice's change reads on and off, not its picks", () => {
  const trials: SettingDef = def("trials", {
    kind: kindOf(["All six", "Done"], "all six"),
  });
  expect(
    settingsChanges([trials], {}, { trials: "done" }).map((c) => [
      c.before,
      c.after,
    ]),
  ).toEqual([["off", "on"]]);
});

/** `n` toggles, s0 up, all on by default. */
const toggles = (n: number): SettingDef[] =>
  Array.from({ length: n }, (_, i) =>
    def(`s${i}`, { kind: { type: "toggle", default: true } }),
  );

test("lists a few settings and counts many", () => {
  expect(summary([], {})).toBe("Nothing extra");
  expect(summary(toggles(4), {})).toBe("S0, S1, S2, S3");
  expect(summary(toggles(5), {})).toBe("5 settings on");
  expect(summary(toggles(5), { s0: false })).toBe("S1, S2, S3, S4");
});

test("a summary splits into one part per setting for badges", () => {
  expect(summaryParts([], {})).toEqual(["Nothing extra"]);
  expect(summaryParts(toggles(2), {})).toEqual(["S0", "S1"]);
  expect(summaryParts(toggles(5), {})).toEqual(["5 settings on"]);
});

test("a parent turns its children on and stands in for them", () => {
  const child = def("s1", { parent: "s0" });
  const schema = [def("s0"), child, def("s2", { parent: "s0" })];
  expect(isOn(child, { s1: false }, schema)).toBe(false);
  expect(isOn(child, { s0: true, s1: false }, schema)).toBe(true);
  expect(summary(schema, { s0: true })).toBe("S0");
  expect(summary(schema, { s2: true })).toBe("S2");
});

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

test("a row's label drops what its parent already says", () => {
  const parent = def("p", { label: "No Lens" });
  const child = def("c", { label: "No Lens: Fake Well", parent: "p" });
  const named = def("n", { label: "Skip Owl", parent: "p" });
  const schema = [parent, child, named];
  expect(schema.map((d) => rowLabel(d, schema))).toEqual([
    "No Lens",
    "Fake Well",
    "Skip Owl",
  ]);
  // Everywhere else it keeps its full name.
  expect(summary(schema, { c: true })).toBe("No Lens: Fake Well");
  expect(settingsChanges(schema, {}, { c: true })[0]?.def.label).toBe(
    "No Lens: Fake Well",
  );
});

test("a label drops what its section's title says, listed or on a row", () => {
  const story = def("s", { label: "NPC Souls: Story", section: "NPC Souls" });
  const bow = def("b", { label: "Bow", section: "Both Ages" });
  const schema = [story, bow];
  expect(schema.map(listLabel)).toEqual(["Story", "Bow"]);
  expect(schema.map((d) => rowLabel(d, schema))).toEqual(["Story", "Bow"]);
});

/** A toggle `door`, and the choice `age` whose Adult forces it on and starts
 * with a sword. */
const door = def("door", { label: "Door" });
const age = choice(
  "age",
  [
    opt("child", "Child"),
    opt("adult", "Adult", { forces: ["door"], starts: ["sword"] }),
  ],
  { label: "Age" },
);

/** The choice `gate`, open by default, and an `age` whose Adult forces it
 * open. */
const gate = choice("gate", [opt("open", "Open"), opt("shut", "Shut")], {
  label: "Gate",
});
const opens = choice(
  "age",
  [opt("child", "Child"), opt("adult", "Adult", { forces: ["gate=open"] })],
  { label: "Age" },
);

test("a choice's pick forces toggles on and gives start words", () => {
  const schema = [age, door];
  expect(forcer(door, { door: false }, schema)).toBeUndefined();
  expect(isOn(door, { door: false }, schema)).toBe(false);
  const adult = { age: "adult", door: false };
  expect(forcer(door, adult, schema)).toBe(age);
  expect(isOn(door, adult, schema)).toBe(true);
  expect(summary(schema, adult)).toBe("Age: Adult");
  expect(startForcers(schema, adult)).toEqual([{ def: age, words: ["sword"] }]);
  expect(startForcers(schema, {})).toEqual([]);
});

test("one that's always on in a randomizer locks itself on there", () => {
  const warp = def("warp", { always: true });
  const extra = def("extra");
  const sold = def("sold", {
    randomizes: true,
    requires: [{ id: "extra", not: null, is: null, holds: null }],
  });
  const chests = def("chests", { randomizes: true });
  const start = choice("age", [
    opt("child", "Child"),
    opt("adult", "Adult", { forces: ["chests"] }),
  ]);
  const schema = [start, extra, sold, chests, warp];
  const on = (settings: Settings) => isOn(warp, settings, schema);
  // Vanilla+: its own value counts.
  expect(on({})).toBe(false);
  expect(on({ warp: true })).toBe(true);
  expect(forcer(warp, { warp: true }, schema)).toBeUndefined();
  expect(on({ extra: true })).toBe(false);
  // One waiting on another does nothing, so it doesn't count.
  expect(on({ sold: true })).toBe(false);
  expect(on({ sold: true, extra: true })).toBe(true);
  expect(forcer(warp, { chests: true, warp: false }, schema)).toBe(warp);
  expect(on({ chests: true, warp: false })).toBe(true);
  // Nor does one at its default, unless a pick turns it on.
  expect(on({ chests: false })).toBe(false);
  expect(on({ age: "adult" })).toBe(true);
  // A summary leaves it out, as nothing the player picked.
  expect(summary(schema, { chests: true })).toBe("CHESTS");
});

test("a choice's pick forces another choice's pick", () => {
  const gated = [opens, gate];
  const shut = { age: "adult", gate: "shut" };
  expect(forcer(gate, shut, gated)).toBe(opens);
  expect(forcedPick(gate, shut, gated)?.id).toBe("open");
  expect(forcedPick(gate, { gate: "shut" }, gated)).toBeUndefined();
  expect(summary(gated, shut)).toBe("Age: Adult");
});

test("whatever its pick, a choice affects what any pick forces", () => {
  const gated = [opens, gate];
  expect(affects(opens, [door, ...gated])).toEqual([gate]);
  expect(affects(age, [door, ...gated])).toEqual([door]);
  expect(affects(gate, gated)).toEqual([]);
  expect(affects(door, [age, door])).toEqual([]);
});

test("forced start words join an inventory once each", () => {
  expect(withForced({ sword: 2, bow: 1 }, ["sword", "hook"])).toEqual({
    sword: 2,
    bow: 1,
    hook: 1,
  });
});

test("a setting is left out while the toggle it needs is off", () => {
  const gifts = def("s0", { label: "S0" });
  const reward = def("s1", {
    label: "S1",
    kind: { type: "toggle", default: true },
    requires: [{ id: gifts.id, not: null, is: null, holds: null }],
  });
  const schema = [gifts, reward];
  expect(unmet(reward, {}, schema)?.[0]?.id).toBe(gifts.id);
  expect(summary(schema, {})).toBe("Nothing extra");
  expect(unmet(reward, { s0: true }, schema)).toBeUndefined();
  expect(summary(schema, { s0: true })).toBe("S0, S1");
});

test("a setting that needs a randomizer waits until something makes one", () => {
  const chests = def("chests", { randomizes: true });
  const packs = def("packs", {
    also: [{ id: RANDOMIZER, not: null, is: null, holds: null }],
  });
  const schema = [chests, packs];
  expect(unmet(packs, {}, schema)?.[0]?.id).toBe(RANDOMIZER);
  expect(unmet(packs, { chests: true }, schema)).toBeUndefined();
});

test("a setting is left out while the choice it needs sits at its pick", () => {
  const mode = choice(
    "mode",
    [opt("normal", "Normal"), opt("freed", "Freed")],
    {
      label: "Mode",
    },
  );
  const keys = def("keys", {
    label: "Keys",
    kind: { type: "toggle", default: true },
    requires: [{ id: mode.id, not: "freed", is: null, holds: null }],
  });
  const schema = [mode, keys];
  expect(unmet(keys, {}, schema)).toBeUndefined();
  expect(unmet(keys, { mode: "freed" }, schema)?.[0]?.id).toBe(mode.id);
});

test("a setting with several needs waits only while none is met", () => {
  const sold = def("sold", { label: "Sold" });
  const beans = choice(
    "beans",
    [opt("vanilla", "Vanilla"), opt("shuffled", "Shuffled")],
    {
      label: "Beans",
    },
  );
  const start = def("start", {
    label: "Start",
    kind: { type: "inventory", default: {} },
  });
  const plant = def("plant", {
    label: "Plant",
    kind: { type: "toggle", default: true },
    requires: [
      { id: sold.id, not: null, is: null, holds: null },
      { id: beans.id, not: "vanilla", is: null, holds: null },
      { id: start.id, not: null, is: null, holds: "magic-beans" },
    ],
  });
  const schema = [sold, beans, start, plant];
  expect(unmet(plant, {}, schema)).toHaveLength(3);
  expect(unmet(plant, { sold: true }, schema)).toBeUndefined();
  expect(unmet(plant, { beans: "shuffled" }, schema)).toBeUndefined();
  expect(unmet(plant, { start: { "magic-beans": 3 } }, schema)).toBeUndefined();
  expect(unmet(plant, { start: { "magic-beans": 0 } }, schema)).toHaveLength(3);
});

test("a setting waits while either of its two lists has nothing met", () => {
  const stones = choice(
    "stones",
    [opt("needed", "Needed"), opt("the-way", "The Way")],
    { label: "Stones" },
  );
  const doors = def("doors", { label: "Doors" });
  const worlds = def("worlds", { label: "Worlds" });
  const on = (id: string) => ({ id, not: null, is: null, holds: null });
  const hints = def("hints", {
    label: "Hints",
    requires: [on(doors.id), on(worlds.id)],
    also: [{ id: stones.id, not: "the-way", is: null, holds: null }],
  });
  const schema = [stones, doors, worlds, hints];
  expect(unmet(hints, {}, schema)).toBe(hints.requires);
  expect(unmet(hints, { worlds: true }, schema)).toBeUndefined();
  const way = { worlds: true, stones: "the-way" };
  expect(unmet(hints, way, schema)).toBe(hints.also);
});

test("a number waits for its mode's pick, and for what the mode waits on", () => {
  const sells = def("sells", { label: "Sells" });
  const mode = choice(
    "mode",
    [opt("balanced", "Balanced"), opt("fixed", "Fixed")],
    {
      label: "Mode",
      requires: [{ id: sells.id, not: null, is: null, holds: null }],
    },
  );
  const fixed = def("fixed", {
    label: "Fixed",
    kind: { type: "number", default: 40, min: 0, max: 1000, step: 5 },
    requires: [{ id: mode.id, not: null, is: "fixed", holds: null }],
  });
  const schema = [sells, mode, fixed];
  expect(unmet(fixed, { sells: true }, schema)).toHaveLength(1);
  expect(unmet(fixed, { sells: true, mode: "fixed" }, schema)).toBeUndefined();
  // Its mode at Fixed does nothing while nothing sells.
  expect(unmet(fixed, { mode: "fixed" }, schema)).toHaveLength(1);
});

test("a choice is summed up only off its default", () => {
  const size = choice("size", [opt("big", "Big"), opt("small", "Small")], {
    label: "Size",
  });
  expect(summary([size], {})).toBe("Nothing extra");
  expect(summary([size], { size: "small" })).toBe("Size: Small");
  expect(chosen(size, { size: "gone" })?.id).toBe("big");
  expect(isOn(size, { size: "small" }, [size])).toBe(false);
  expect(isChanged(size, { size: "gone" })).toBe(false);
  expect(isChanged(size, { size: "small" })).toBe(true);
});

test("a toggle is changed only when its own value leaves the default", () => {
  const on = def("s0", { kind: { type: "toggle", default: true } });
  expect(isChanged(on, {})).toBe(false);
  expect(isChanged(on, { s0: true })).toBe(false);
  expect(isChanged(on, { s0: false })).toBe(true);
});

test("a patch sets values and puts undefined ones back to default", () => {
  const settings = { s0: false, other: true };
  expect(patched(settings, { s1: true, other: undefined })).toEqual({
    s0: false,
    s1: true,
  });
  expect(patched(settings, defaults(toggles(1)))).toEqual({ other: true });
});

/** Toggles `all` (with its child `one`) and `x`, and the choice `size`. */
function diffSchema(): SettingDef[] {
  const size = choice("size", [
    opt("a", "Big"),
    opt("b", "Small"),
    opt("c", "Tiny"),
  ]);
  return [def("all"), def("one", { parent: "all" }), def("x"), size];
}

test("a diff lists effective changes, with a parent standing in", () => {
  const schema = diffSchema();
  const lines = (before: Settings, after: Settings) =>
    settingsChanges(schema, before, after).map(
      (c) => `${c.def.label}: ${c.before} → ${c.after}`,
    );
  expect(lines({}, { x: false, size: "a" })).toEqual([]);
  expect(lines({}, { x: true, size: "b" })).toEqual([
    "X: off → on",
    "SIZE: Big → Small",
  ]);
  expect(lines({ one: true }, { all: true })).toEqual(["ALL: off → on"]);
});

test("chips are marked new or gone against a base", () => {
  const schema = diffSchema();
  const marked = (settings: Settings, base: Settings | null) =>
    markedChips(schema, schema, settings, base);
  expect(marked({ x: true, size: "b" }, null)).toEqual([
    { id: "x", label: "X" },
    { id: "size", label: "SIZE", value: "Small" },
  ]);
  expect(marked({ x: true, size: "c" }, { x: true, size: "b" })).toEqual([
    { id: "x", label: "X" },
    { id: "size", label: "SIZE", value: "Tiny", mark: "new", was: "Small" },
  ]);
  expect(marked({ size: "b" }, { x: true })).toEqual([
    { id: "x", label: "X", mark: "gone" },
    { id: "size", label: "SIZE", value: "Small", mark: "new" },
  ]);
  // A child its parent now covers isn't gone: the parent stands in.
  expect(marked({ all: true }, { one: true })).toEqual([
    { id: "all", label: "ALL", mark: "new" },
  ]);
});

test("a starting inventory is changed while it differs from its default", () => {
  const start = def("s0", {
    label: "Start",
    kind: { type: "inventory", default: {} },
  });
  expect(isChanged(start, {})).toBe(false);
  expect(isChanged(start, { s0: {} })).toBe(false);
  const two = { s0: { hookshot: 1, bombs: 20 } };
  expect(isChanged(start, two)).toBe(true);
  expect(isOn(start, two, [start])).toBe(false);
  expect(summary([start], two)).toBe("Start: 2 items");
  expect(settingsChanges([start], {}, two)).toMatchObject([
    { before: "nothing", after: "hookshot, bombs ×20" },
  ]);
  // A swap that holds as many things is still new, and says what it was.
  const swapped = { s0: { bow: 1, bombs: 20 } };
  expect(markedChips([start], [start], swapped, two)).toEqual([
    { id: "s0", label: "Start", value: "2 items", mark: "new", was: "2 items" },
  ]);
  expect(markedChips([start], [start], two, two)).toEqual([
    { id: "s0", label: "Start", value: "2 items" },
  ]);
});

test("an unset starting inventory holds its default, and emptied it's changed", () => {
  const start = def("s0", {
    label: "Start",
    kind: { type: "inventory", default: { "master-sword": 1 } },
  });
  expect(startOf(start, {})).toEqual({ "master-sword": 1 });
  expect(isChanged(start, {})).toBe(false);
  expect(isChanged(start, { s0: { "master-sword": 1 } })).toBe(false);
  expect(isChanged(start, { s0: {} })).toBe(true);
  expect(summary([start], {})).toBe("Start: 1 item");
});

test("a setting's value names what it gives the grid", () => {
  const met = def("fake-met", {
    label: "Met Fake",
    gives: [
      {
        value: "on",
        words: ["zeldas-letter"],
        unless: null,
        randomizer: false,
      },
    ],
  });
  const fort = choice(
    "fake-fort",
    [opt("normal", "Normal"), opt("freed", "Freed")],
    {
      label: "Fake Fort",
      gives: [
        {
          value: "freed",
          words: ["gerudo-card"],
          unless: "fake-gifts",
          randomizer: false,
        },
      ],
    },
  );
  const lift = def("fake-lift", {
    label: "Fake Lift",
    gives: [
      {
        value: "off",
        words: ["power-bracelet"],
        unless: null,
        randomizer: true,
      },
    ],
  });
  const gifts = def("fake-gifts", { label: "Fake Gifts" });
  const chests = def("fake-chests", { randomizes: true });
  const schema = [met, fort, lift, gifts, chests];
  const off = startGivers(schema, { "fake-lift": true });
  expect(off).toEqual([]);
  // Only a randomizer gives what an unshuffled ability does.
  expect(startGivers(schema, {})).toEqual([]);
  const given = startGivers(schema, {
    "fake-met": true,
    "fake-fort": "freed",
    "fake-chests": true,
  });
  expect(given.map((g) => [g.name, g.words])).toEqual([
    ["Met Fake", ["zeldas-letter"]],
    ["Fake Fort: Freed", ["gerudo-card"]],
    ["Fake Lift: Off", ["power-bracelet"]],
  ]);
  const shuffled = startGivers(schema, {
    "fake-fort": "freed",
    "fake-gifts": true,
    "fake-lift": true,
  });
  expect(shuffled).toEqual([]);
});

test("a setting hides while unmet only when what it needs shares its section", () => {
  const shops = def("shops", { label: "Shops" });
  const price = def("price", {
    label: "Price",
    requires: [{ id: shops.id, not: null, is: null, holds: null }],
  });
  const elsewhere = def("elsewhere", {
    label: "Elsewhere",
    section: "Another section",
    requires: [{ id: shops.id, not: null, is: null, holds: null }],
  });
  const either = def("either", {
    label: "Either",
    requires: [
      { id: shops.id, not: null, is: null, holds: null },
      { id: elsewhere.id, not: null, is: null, holds: null },
    ],
  });
  const schema = [shops, price, elsewhere, either];
  expect(tucked(price, {}, schema)).toBe(true);
  expect(tucked(price, { shops: true }, schema)).toBe(false);
  // Its lock names the way from another section.
  expect(tucked(elsewhere, {}, schema)).toBe(false);
  // One way out of view keeps the lock too.
  expect(tucked(either, {}, schema)).toBe(false);
  expect(tucked(shops, {}, schema)).toBe(false);
});

test("a goal holds its default until set, and is summed up off it", () => {
  const goal = def("goal", {
    kind: { type: "goal", default: "6 of medallions" },
  });
  expect(goalOf(goal, {})).toBe("6 of medallions");
  expect(isChanged(goal, {})).toBe(false);
  expect(summary([goal], {})).toBe("Nothing extra");
  const set: Settings = { goal: "2 of stones" };
  expect(goalOf(goal, set)).toBe("2 of stones");
  expect(isChanged(goal, set)).toBe(true);
  expect(summary([goal], set)).toBe("GOAL: 2 of stones");
  expect(settingsChanges([goal], {}, set)).toEqual([
    { def: goal, before: "6 of medallions", after: "2 of stones" },
  ]);
  expect(goalOf(def("other"), set)).toBeUndefined();
});

test("a number holds its default until set, and is summed up off it", () => {
  const price = def("price", {
    kind: { type: "number", default: 40, min: 0, max: 1000, step: 5 },
  });
  expect(numberOf(price, {})).toBe(40);
  expect(isChanged(price, {})).toBe(false);
  expect(summary([price], {})).toBe("Nothing extra");
  const set: Settings = { price: 90 };
  expect(numberOf(price, set)).toBe(90);
  expect(isChanged(price, set)).toBe(true);
  expect(summary([price], set)).toBe("PRICE: 90");
  expect(settingsChanges([price], {}, set)).toEqual([
    { def: price, before: "40", after: "90" },
  ]);
  expect(numberOf(def("other"), set)).toBeUndefined();
});

/** A choice whose Stone waits on Rewards leaving Vanilla. */
const rewards = choice("rewards", [
  opt("vanilla", "Vanilla"),
  opt("bosses", "Bosses"),
]);
const needsRewards = {
  id: "rewards",
  not: "vanilla",
  is: null,
  holds: null,
};
const pocket = choice(
  "pocket",
  [
    opt("off", "Off"),
    opt("stone", "Stone", { requires: [needsRewards] }),
    opt("anything", "Anything"),
  ],
  { randomizes: true },
);

test("a pick that waits plays as its choice's base", () => {
  const schema = [rewards, pocket];
  const at = (settings: Settings) => played(pocket, settings, schema)?.id;
  expect(at({ pocket: "stone" })).toBe("off");
  expect(at({ pocket: "stone", rewards: "bosses" })).toBe("stone");
  expect(at({ pocket: "anything" })).toBe("anything");
  expect(randomized({ pocket: "stone" }, schema)).toBe(false);
  expect(randomized({ pocket: "stone", rewards: "bosses" }, schema)).toBe(true);
  expect(summary(schema, { pocket: "stone" })).toBe(summary(schema, {}));
});

test("the picks that wait are listed with what they need", () => {
  const schema = [rewards, pocket];
  expect(waitingPicks(pocket, {}, schema)).toBe("stone");
  expect(waitingPicks(pocket, { rewards: "bosses" }, schema)).toBe("");
});
