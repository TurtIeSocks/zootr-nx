import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type SettingDef, type StartInventory } from "@/bindings";
import type { FullConfig } from "@/lib/config";
import { changeDraft } from "@/stores/draft";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { runRow, summary } from "@/test/fixtures";
import {
  choice,
  installed,
  saved,
  schema,
  show,
  toggle,
} from "@/test/settings-view";
import { toasted } from "@/test/toasts";

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
  useUi.setPath("settings", { closed: [], reset: "defaults", picks: {} });
});

test("an untested description becomes a badge", () => {
  show();
  expect(screen.getByText("Untested")).toBeTruthy();
  expect(screen.getByText("Pop-ups go")).toBeTruthy();
  expect(screen.queryByText(/Untested\./)).toBeNull();
});

test("an experimental setting shows only with developer tools, marked", () => {
  const defs = [
    ...schema,
    toggle("fake-doors", "Fake doors", { experimental: true }),
  ];
  show({ defs });
  expect(screen.queryByText("Fake doors")).toBeNull();
  cleanup();
  show({ defs, devTools: true });
  expect(screen.getByText("Fake doors")).toBeTruthy();
  expect(screen.getByText("Experimental")).toBeTruthy();
});

test("a setting the AP world leaves out is marked, saying why on focus", async () => {
  show({
    defs: [
      toggle("fake-traps", "Fake traps", {
        archipelago: { ap: "later", why: "the item pool" },
      }),
      toggle("open-forest", "Open forest"),
    ],
  });
  const marks = screen.getAllByText("Not in AP");
  expect(marks).toHaveLength(1);
  fireEvent.focus(marks[0] as HTMLElement);
  expect((await screen.findByRole("tooltip")).textContent).toBe(
    "Not in Archipelago yet (the item pool)",
  );
});

test("a setting the AP world forces on is marked forced, not left out", async () => {
  show({
    defs: [
      toggle("fake-chests", "Fake chests", {
        archipelago: { ap: "on-until", why: "check kinds" },
      }),
    ],
  });
  expect(screen.queryByText("Not in AP")).toBeNull();
  fireEvent.focus(screen.getByText("Forced in AP"));
  expect((await screen.findByRole("tooltip")).textContent).toBe(
    "Always on in Archipelago for now (check kinds)",
  );
});

test("a choice's picks the AP world leaves out are listed under it", () => {
  const keys = choice("fake-keys", "Fake keys", [
    "Vanilla",
    "Rings",
    "Singles",
  ]);
  if (keys.kind.type !== "choice") throw new Error("a choice");
  for (const o of keys.kind.options.slice(1)) {
    o.archipelago = { ap: "later", why: "keys" };
  }
  show({ defs: [keys] });
  expect(screen.getByText("Rings, Singles")).toBeTruthy();
  expect(screen.getAllByText("Not in AP")).toHaveLength(1);
});

test("a checklist item the AP world leaves out is marked", () => {
  const lake = cutscene("lake", "Lake Hylia", null, "By area");
  show({
    defs: [
      cutscene("kokiri", "Kokiri Forest", null, "By area"),
      { ...lake, archipelago: { ap: "never", why: "fake reason" } },
    ],
    section: "Cutscenes",
  });
  const item = screen.getByRole("checkbox", { name: "Lake Hylia" });
  expect(
    within(item.closest("label") as HTMLElement).getByText("Not in AP"),
  ).toBeTruthy();
  expect(screen.getAllByText("Not in AP")).toHaveLength(1);
});

test("a changed setting can be reset, alone or with its group", async () => {
  const onChange = show({
    seed: installed({}),
    settings: { "open-forest": true, "chest-size": "all small", other: 1 },
  });
  fireEvent.click(screen.getByRole("button", { name: "Reset Open forest" }));
  await waitFor(() =>
    expect(saved(onChange)).toEqual({ "chest-size": "all small", other: 1 }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Reset to Defaults" }));
  await waitFor(() => expect(saved(onChange)).toEqual({ other: 1 }));
  expect(screen.queryByRole("button", { name: "Reset Skip the intro" })).toBe(
    null,
  );
});

/** Whether the row named `label` shows the change dot. */
const dotted = (label: string) =>
  within(
    screen.getByText(label, { selector: "label" }).parentElement as HTMLElement,
  ).queryByLabelText("changed") !== null;

test("dots mark what differs from the last seed, not the defaults", () => {
  show({
    settings: { "open-forest": true, "chest-size": "all small" },
    seed: installed({ "open-forest": true }),
  });
  expect(dotted("Chest size")).toBe(true);
  expect(dotted("Open forest")).toBe(false);
});

test("the row reset puts the last seed's value back", async () => {
  const onChange = show({
    settings: { "chest-size": "all small" },
    seed: installed({ "chest-size": "all small", "open-forest": true }),
  });
  fireEvent.click(screen.getByRole("button", { name: "Reset Open forest" }));
  await waitFor(() =>
    expect(saved(onChange)).toEqual({
      "chest-size": "all small",
      "open-forest": true,
    }),
  );
});

const cutscene = (
  id: string,
  label: string,
  parent: string | null,
  section: string | null = null,
) =>
  toggle(id, label, {
    group: "Cutscenes",
    parent,
    section: section ?? "Cutscenes",
    list: section !== null,
  });

const all = "skip-cutscenes";
const cutscenes = [
  cutscene(all, "Skip all cutscenes", null),
  cutscene("skip-owl", "Skip Kaepora Gaebora", all),
  cutscene("kokiri", "Kokiri Forest", null, "By area"),
  cutscene("field", "Hyrule Field", null, "By area"),
  cutscene("lake", "Lake Hylia", all, "By area"),
];

test("a child of an on parent is locked, with the reason", () => {
  show({ defs: cutscenes, section: "Cutscenes", settings: { [all]: true } });
  const owl = screen.getByRole("switch", { name: "Skip Kaepora Gaebora" });
  expect(owl.getAttribute("aria-checked")).toBe("true");
  expect(owl.hasAttribute("disabled")).toBe(true);
  expect(screen.getAllByText("Skip all cutscenes").length).toBeGreaterThan(1);
  expect(screen.getAllByText(/On because of/).length).toBeGreaterThan(0);
  expect(
    screen
      .getByRole("switch", { name: "Skip all cutscenes" })
      .hasAttribute("disabled"),
  ).toBe(false);
});

test("a list section is a checklist with its count, open until closed", async () => {
  const onChange = show({
    defs: cutscenes,
    section: "Cutscenes",
    settings: { kokiri: true },
  });
  const head = screen.getByRole("button", { name: /^By area/ });
  expect(head.getAttribute("aria-expanded")).toBe("true");
  expect(within(head).getByText("1 of 3 on")).toBeTruthy();
  fireEvent.click(head);
  expect(head.getAttribute("aria-expanded")).toBe("false");
  expect(useUi.getState().settings.closed).toEqual(["Cutscenes/By area"]);
  fireEvent.click(head);
  expect(head.getAttribute("aria-expanded")).toBe("true");
  const field = screen.getByRole("checkbox", { name: "Hyrule Field" });
  fireEvent.click(field);
  expect(saved(onChange)).toEqual({ kokiri: true, field: true });
  await waitFor(() => expect(within(head).getByText("2 of 3 on")).toBeTruthy());
  fireEvent.click(screen.getByRole("button", { name: "All in By area" }));
  expect(saved(onChange)).toEqual({ kokiri: true, field: true, lake: true });
});

test("a run's drift bar counts what differs from its seed", () => {
  show({ seed: installed({}) });
  expect(screen.queryByText(/since this seed/)).toBeNull();
  cleanup();
  show({ seed: installed({}), settings: { "open-forest": true } });
  expect(screen.getByText("1 change since this seed")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Regenerate" })).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Apply to This Run" }),
  ).toBeNull();
});

test("the defaults for new runs have no seed to differ from: no bar, no dots", () => {
  // Even with a seed installed: it is some run's, not these defaults'.
  show({
    settings: { "open-forest": true },
    older: [installed({ "chest-size": "all small" })],
  });
  expect(screen.queryByText(/change/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
  expect(dotted("Open forest")).toBe(false);
});

test("a run with no seed yet has no bar either", () => {
  const row = runRow({}, { state: "new" });
  useRuns.setState({ rows: [row], loaded: true });
  show({ settings: { "open-forest": true } });
  expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
});

test("a checklist item shows the dot when it differs from the last seed", () => {
  show({
    defs: cutscenes,
    section: "Cutscenes",
    settings: { kokiri: true, field: true },
    seed: installed({ field: true }),
  });
  const item = (label: string) =>
    within(screen.getByText(label).closest("label") as HTMLElement);
  expect(item("Kokiri Forest").queryByLabelText("changed")).not.toBeNull();
  expect(item("Hyrule Field").queryByLabelText("changed")).toBeNull();
});

/** The header action named `name`. */
const action = (name: string | RegExp) => screen.getByRole("button", { name });

test("Reset to Defaults says why while nothing differs from them", () => {
  const onChange = show();
  const reset = action("Reset to Defaults");
  expect(reset.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(reset);
  expect(onChange).not.toHaveBeenCalled();
});

test("All and None write only what changes, skipping locked toggles", async () => {
  const onChange = show({
    defs: cutscenes,
    section: "Cutscenes",
    settings: { [all]: true, kokiri: true },
  });
  // The lake is on because of its parent: left alone.
  fireEvent.click(action("All in By area"));
  await waitFor(() =>
    expect(saved(onChange)).toEqual({ [all]: true, kokiri: true, field: true }),
  );
  cleanup();
  const again = show({
    defs: cutscenes,
    section: "Cutscenes",
    settings: { [all]: true, kokiri: true },
  });
  fireEvent.click(action("None in Cutscenes"));
  await waitFor(() =>
    expect(saved(again)).toEqual({ [all]: false, kokiri: true }),
  );
});

test("All says why when every toggle in its section is already on", () => {
  show({
    defs: cutscenes,
    section: "Cutscenes",
    settings: { [all]: true, kokiri: true, field: true },
  });
  expect(action("All in By area").getAttribute("aria-disabled")).toBe("true");
  expect(action("All in Cutscenes").getAttribute("aria-disabled")).toBe("true");
  expect(action("None in Cutscenes").getAttribute("aria-disabled")).toBeNull();
});

test("a section of rows heads itself with its description and count", () => {
  show({ settings: { "open-forest": true } });
  const head = screen.getByRole("button", { name: /^Fake section/ });
  expect(within(head).getByText("Fake about")).toBeTruthy();
  // Open forest on, Skip the intro on by default. Off: Menus open, and both
  // choices at their defaults.
  expect(within(head).getByText("2 of 5 on")).toBeTruthy();
});

test("a section with no toggles counts what's off its defaults as on", () => {
  show({
    defs: [
      choice("chest-size", "Chest size", ["Vanilla", "Big"]),
      choice("age", "Age", ["Child", "Adult", "Random"]),
    ],
    settings: { age: "adult" },
  });
  const head = screen.getByRole("button", { name: /^Fake section/ });
  expect(within(head).getByText("1 of 2 on")).toBeTruthy();
});

test("a section of rows turns its toggles all on or all off", async () => {
  const setConfig = show({ settings: { "open-forest": true } });
  fireEvent.click(screen.getByRole("button", { name: "All in Fake section" }));
  await waitFor(() =>
    expect(saved(setConfig)).toEqual({ "open-forest": true, menus: true }),
  );
  fireEvent.click(screen.getByRole("button", { name: "None in Fake section" }));
  await waitFor(() =>
    expect(saved(setConfig)).toEqual({
      "open-forest": false,
      "skip-intro": false,
      menus: false,
    }),
  );
});

test("All and None swap a section's picks, the last ones kept", async () => {
  const size = choice("chest-size", "Chest size", ["Vanilla", "Big", "Small"]);
  const onChange = show({
    defs: [{ ...size, all: "small" }],
    settings: { "chest-size": "big" },
  });
  const press = async (word: "All" | "None", want: object) => {
    fireEvent.click(action(`${word} in Fake section`));
    await waitFor(() => expect(saved(onChange)).toEqual(want));
  };
  await press("None", {});
  await waitFor(() =>
    expect(useUi.getState().settings.picks).toEqual({ "chest-size": "big" }),
  );
  await press("All", { "chest-size": "big" });
  await press("All", { "chest-size": "small" });
  await press("All", { "chest-size": "big" });
});

test("a pick replaced by hand or by a reset is kept for All", async () => {
  const size = choice("chest-size", "Chest size", ["Vanilla", "Big", "Small"]);
  const kept = (pick: string) =>
    waitFor(() =>
      expect(useUi.getState().settings.picks).toEqual({ "chest-size": pick }),
    );
  show({ defs: [size], settings: { "chest-size": "big" } });
  await act(() => changeDraft({ "chest-size": "small" }));
  await kept("big");
  fireEvent.click(action("Reset to Defaults"));
  await kept("small");
});

/** Opens the reset's menu and picks `name`. */
async function pickReset(name: RegExp) {
  fireEvent.keyDown(action("More ways to reset"), { key: "Enter" });
  fireEvent.click(await screen.findByRole("menuitem", { name }));
}

test("in a run, Reset to This Seed puts the seed's values back, and leads after", async () => {
  const setConfig = show({
    settings: { "open-forest": true, "chest-size": "all small" },
    seed: installed({ "chest-size": "all small", menus: true }),
  });
  await pickReset(/Reset to This Seed/);
  await waitFor(() =>
    expect(saved(setConfig)).toEqual({
      "chest-size": "all small",
      menus: true,
    }),
  );
  expect(useUi.getState().settings.reset).toBe("seed");
  expect(action(/^Reset to This Seed/)).toBeTruthy();
});

test("with no seed built, the defaults lead, and the menu says why", async () => {
  useUi.setPath("settings.reset", "seed");
  show({ settings: { "open-forest": true } });
  expect(action(/^Reset to Defaults/).getAttribute("aria-disabled")).toBeNull();
  fireEvent.keyDown(action("More ways to reset"), { key: "Enter" });
  const item = await screen.findByRole("menuitem", {
    name: /Reset to Last Seed/,
  });
  expect(item.textContent).toContain("No seed built yet");
});

test("the drift bar shows on every settings page, the same as on a group", () => {
  for (const section of ["settings", "targets", "plando", "mods"]) {
    show({
      section,
      devTools: true,
      seed: installed({}),
      settings: { "open-forest": true },
    });
    expect(screen.getByText("1 change since this seed")).toBeTruthy();
    cleanup();
  }
});

test("Review lists the changes and puts the base's settings back", async () => {
  const onChange = show({
    seed: installed({ "chest-size": "all small" }),
    settings: { "open-forest": true, "chest-size": "all small" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review" }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Back to This Seed" }),
  );
  await waitFor(() =>
    expect(saved(onChange)).toEqual({ "chest-size": "all small" }),
  );
});

test("a page's unsaved bar takes the drift bar's place while it shows", () => {
  show({
    section: "targets",
    devTools: true,
    seed: installed({}),
    settings: { "open-forest": true },
  });
  fireEvent.click(screen.getByRole("button", { name: /Add a Target/ }));
  expect(screen.getByText("Unsaved changes to targets")).toBeTruthy();
  expect(screen.queryByText(/1 change since/)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  expect(screen.getByText("Unsaved changes to targets")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Really discard?" }));
  expect(screen.getByText("1 change since this seed")).toBeTruthy();
});

test("a closed section is still closed after leaving the page", () => {
  show({ defs: cutscenes, section: "Cutscenes" });
  fireEvent.click(screen.getByRole("button", { name: /^Cutscenes/ }));
  cleanup();
  show({ defs: cutscenes, section: "Cutscenes" });
  const expanded = (name: RegExp) =>
    screen.getByRole("button", { name }).getAttribute("aria-expanded");
  expect(expanded(/^Cutscenes/)).toBe("false");
  expect(expanded(/^By area/)).toBe("true");
});

test("a locked checklist item stays put, and None leaves it on", () => {
  const onChange = show({
    defs: cutscenes,
    section: "Cutscenes",
    settings: { [all]: true, kokiri: true },
  });
  const head = screen.getByRole("button", { name: /^By area/ });
  expect(within(head).getByText("2 of 3 on")).toBeTruthy();
  fireEvent.click(head);
  const lake = screen.getByRole("checkbox", { name: "Lake Hylia" });
  expect(lake.getAttribute("aria-checked")).toBe("true");
  expect(lake.hasAttribute("disabled")).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "None in By area" }));
  expect(saved(onChange)).toEqual({ [all]: true, kokiri: false });
});

test("a change that fails to save toasts why", async () => {
  const setConfig = show();
  setConfig.mockResolvedValue({ status: "error", error: "Read-only file" });
  fireEvent.click(screen.getByRole("switch", { name: "Open forest" }));
  await toasted("Read-only file");
});

/** The made-up grid a starting inventory draws: one Hookshot cell. */
const startView = (tier: number) =>
  Promise.resolve({
    status: "ok" as const,
    data: {
      sections: [
        { section: "Inventory" as const, column: 1, width: 6, shown: true },
      ],
      cells: [
        {
          section: "Inventory" as const,
          label: "Hookshot",
          icon: "Hookshot",
          glyph: "unknown" as const,
          tier,
          tiers: 2,
          count: null,
          row: null,
          hidden: false,
        },
      ],
      caps: [null],
      staged: [tier > 0],
      locked: [],
      bars: [],
      status: [],
    },
  });

const inventory: SettingDef = {
  ...toggle("start-inventory", "Starting inventory", { group: "Inventory" }),
  kind: { type: "inventory", default: {} },
};

test("the starting inventory draws the save editor's grid and saves each click", async () => {
  vi.spyOn(commands, "startItems").mockImplementation((s) =>
    startView(s.hookshot ?? 0),
  );
  const click = vi
    .spyOn(commands, "startClick")
    .mockImplementation((s, _at, intent) =>
      Promise.resolve({
        status: "ok" as const,
        data: (intent === "up" && !s.hookshot
          ? { hookshot: 1 }
          : {}) as StartInventory,
      }),
    );
  const setConfig = show({ defs: [inventory], section: "Inventory" });
  const tile = await screen.findByRole("button", { name: /^Hookshot/ });
  fireEvent.click(tile);
  await waitFor(() =>
    expect(saved(setConfig)).toEqual({ "start-inventory": { hookshot: 1 } }),
  );
  expect(click).toHaveBeenLastCalledWith({}, 0, "up", expect.anything());
  await screen.findByRole("button", { name: /Hookshot.*changed/ });
  fireEvent.contextMenu(screen.getByRole("button", { name: /^Hookshot/ }));
  await waitFor(() => expect(saved(setConfig)).toEqual({}));
  expect(click).toHaveBeenLastCalledWith(
    { hookshot: 1 },
    0,
    "down",
    expect.anything(),
  );
});

test("a default starting inventory emptied saves as empty, not unset", async () => {
  vi.spyOn(commands, "startItems").mockImplementation((s) =>
    startView(s.hookshot ?? 0),
  );
  const click = vi.spyOn(commands, "startClick").mockResolvedValue({
    status: "ok",
    data: {},
  });
  const sword = {
    ...inventory,
    kind: { type: "inventory", default: { hookshot: 1 } },
  } as SettingDef;
  const setConfig = show({ defs: [sword], section: "Inventory" });
  fireEvent.contextMenu(
    await screen.findByRole("button", { name: /^Hookshot/ }),
  );
  await waitFor(() =>
    expect(saved(setConfig)).toEqual({ "start-inventory": {} }),
  );
  expect(click).toHaveBeenLastCalledWith(
    { hookshot: 1 },
    0,
    "down",
    expect.anything(),
  );
});

test("an item a setting gives shows locked, naming it, and a click does nothing", async () => {
  const met = toggle("fake-met", "Met Fake", {
    gives: [
      { value: "on", words: ["hookshot"], unless: null, randomizer: false },
    ],
  });
  const load = vi
    .spyOn(commands, "startItems")
    .mockImplementation((_s, given) =>
      startView(given.length).then((v) => ({
        ...v,
        data: { ...v.data, locked: given.length > 0 ? [0] : [null] },
      })),
    );
  const click = vi.spyOn(commands, "startClick");
  const setConfig = show({
    defs: [met, inventory],
    settings: { "fake-met": true },
    section: "Inventory",
  });
  const tile = await screen.findByRole("button", {
    name: "Hookshot, from Met Fake",
  });
  expect(load).toHaveBeenLastCalledWith(
    {},
    [["hookshot"], ["kokiri-tunic"]],
    expect.anything(),
  );
  fireEvent.click(tile);
  fireEvent.contextMenu(tile);
  expect(click).not.toHaveBeenCalled();
  expect(setConfig).not.toHaveBeenCalled();
});

test("the Kokiri Tunic shows held and locked to every new game", async () => {
  const load = vi
    .spyOn(commands, "startItems")
    .mockImplementation((_s, given) =>
      startView(1).then((v) => ({
        ...v,
        data: {
          ...v.data,
          cells: v.data.cells.map((c) => ({ ...c, label: "Kokiri Tunic" })),
          locked: [given.findIndex((w) => w.includes("kokiri-tunic"))],
        },
      })),
    );
  show({ defs: [inventory], section: "Inventory" });
  await screen.findByRole("button", {
    name: "Kokiri Tunic, from every new game",
  });
  expect(load).toHaveBeenLastCalledWith(
    {},
    [["kokiri-tunic"]],
    expect.anything(),
  );
});

test("a cell the settings keep out shows locked, saying why", async () => {
  vi.spyOn(commands, "startItems").mockImplementation((_s, given) =>
    startView(0).then((v) => ({
      ...v,
      data: { ...v.data, locked: [given.length], bars: ["Needs Fake Moved"] },
    })),
  );
  const click = vi.spyOn(commands, "startClick");
  show({ defs: [inventory], section: "Inventory" });
  const tile = await screen.findByRole("button", {
    name: "Hookshot, needs Fake Moved",
  });
  fireEvent.click(tile);
  expect(click).not.toHaveBeenCalled();
});

test("All starts with the arsenal and None with nothing", async () => {
  vi.spyOn(commands, "startItems").mockImplementation(() => startView(0));
  const arsenal = vi
    .spyOn(commands, "startArsenal")
    .mockImplementation((s) =>
      Promise.resolve({ status: "ok", data: { ...s, longshot: 1 } }),
    );
  const setConfig = show({
    defs: [inventory],
    settings: { "start-inventory": { hookshot: 1 } },
    section: "Inventory",
  });
  await screen.findByRole("button", { name: /^Hookshot/ });
  fireEvent.click(
    screen.getByRole("button", { name: "All in Starting inventory" }),
  );
  await waitFor(() =>
    expect(saved(setConfig)).toEqual({
      "start-inventory": { hookshot: 1, longshot: 1 },
    }),
  );
  expect(arsenal).toHaveBeenCalledWith({ hookshot: 1 }, expect.anything());
  fireEvent.click(
    screen.getByRole("button", { name: "None in Starting inventory" }),
  );
  await waitFor(() => expect(saved(setConfig)).toEqual({}));
});

/** A door Adult forces on. */
const door = toggle("door", "Door");
const age: SettingDef = {
  ...choice("age", "Age", ["Child", "Adult"]),
  kind: {
    type: "choice",
    default: "child",
    off: null,
    options: [
      {
        id: "child",
        label: "Child",
        forces: [],
        starts: [],
        requires: [],
        archipelago: { ap: "offered" },
      },
      {
        id: "adult",
        label: "Adult",
        forces: ["door"],
        starts: [],
        requires: [],
        archipelago: { ap: "offered" },
      },
    ],
  },
};

test("a choice that forces names what it affects, and each name jumps to its row", () => {
  show({ defs: [age, door] });
  // Child forces nothing, yet the caption names what Adult would.
  expect(screen.getByText("Affects")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Door" }));
  const row = document.getElementById("setting-door")?.closest("[data-reveal]");
  expect(row?.classList.contains("animate-flash")).toBe(true);
});

/** A pocket whose Stone waits on Rewards leaving Vanilla. */
const waiting = () => {
  const rewards = choice("rewards", "Rewards", ["Vanilla", "Bosses"]);
  const pocket = choice("pocket", "Pocket", ["Off", "Stone", "Anything"]);
  if (pocket.kind.type === "choice") {
    for (const o of pocket.kind.options) {
      if (o.id !== "stone") continue;
      o.requires = [{ id: "rewards", not: "vanilla", is: null, holds: null }];
    }
  }
  return [rewards, pocket];
};

test("a pick that waits can't be picked, shows as Off and says why", () => {
  show({ defs: waiting(), settings: { pocket: "stone" } });
  const at = (name: string) => screen.getByRole("button", { name });
  expect(at("Stone").hasAttribute("disabled")).toBe(true);
  expect(at("Anything").hasAttribute("disabled")).toBe(false);
  expect(at("Off").getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByText(/Stone: off with/i)).toBeTruthy();
});

test("a pick stops waiting once what it needs is picked", () => {
  show({ defs: waiting(), settings: { pocket: "stone", rewards: "bosses" } });
  const stone = screen.getByRole("button", { name: "Stone" });
  expect(stone.hasAttribute("disabled")).toBe(false);
  expect(stone.getAttribute("aria-pressed")).toBe("true");
  expect(screen.queryByText(/off with/i)).toBeNull();
});

test("a row that's always on in a randomizer is locked there", () => {
  const warp = toggle("warp", "Warp", { always: true });
  const chests = toggle("chests", "Chests", { randomizes: true });
  show({ defs: [warp, chests], settings: { chests: true } });
  const row = screen.getByRole("switch", { name: "Warp" });
  expect(row.getAttribute("aria-checked")).toBe("true");
  expect(row.hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("On in every randomizer")).toBeTruthy();
});

test("a forced row's reason jumps to the setting forcing it", () => {
  show({ defs: [age, door], settings: { age: "adult" } });
  expect(screen.getByText(/On because of/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Age" }));
  const row = document.getElementById("setting-age")?.closest("[data-reveal]");
  expect(row?.classList.contains("animate-flash")).toBe(true);
});

const painted = summary({ colors: { hair: "random" } });
const repainted = { colors: { hair: { hex: "#112233" } } };

test("before its start, a run's colors changed lead to Regenerate", () => {
  show({ seed: painted, config: repainted });
  expect(screen.getByText("1 change since this seed")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Regenerate" })).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Apply to This Run" }),
  ).toBeNull();
});

test("a started run's colors changed: the bar applies them to the run", async () => {
  show({ seed: painted, state: "started", config: repainted });
  expect(screen.getByText("Colors changed")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Regenerate" })).toBeNull();
  // No target here, so nothing could be built: let it through. Its steps
  // come back on a channel, which needs the IPC.
  act(() => useSeeds.setPath("blocked", ""));
  mockIPC(() => {});
  const restyle = vi
    .spyOn(commands, "runRestyle")
    .mockResolvedValue({ status: "ok", data: null });
  // The refresh after it reads the runs, status and history again.
  vi.spyOn(commands, "runs").mockResolvedValue({
    status: "ok",
    data: useRuns.getState().rows,
  });
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: useSeeds.getState().status,
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: useSeeds.getState().history,
  });
  fireEvent.click(screen.getByRole("button", { name: "Apply to This Run" }));
  await waitFor(() =>
    expect(restyle).toHaveBeenCalledWith("fake-run", expect.anything()),
  );
});

test("a started run's bar names what changed: music, or both", () => {
  const scored = summary({ audio: { pools: { area: "shuffle" } } });
  show({ seed: scored, state: "started" });
  expect(screen.getByText("Music changed")).toBeTruthy();
  cleanup();
  show({
    seed: summary({ audio: { pools: { area: "shuffle" } }, colors: {} }),
    state: "started",
    config: repainted,
  });
  expect(screen.getByText("Colors and Music changed")).toBeTruthy();
});

test("a started run is done with its pins: they never raise the bar", () => {
  show({
    seed: painted,
    state: "started",
    config: { colors: painted.colors as never, place: { 7: "Item_A" } },
  });
  expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
  cleanup();
  show({
    seed: painted,
    state: "started",
    config: { ...repainted, place: { 7: "Item_A" } },
  });
  expect(screen.getByText("Colors changed")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Review" }));
  expect(screen.queryByText("Not pinned")).toBeNull();
});

test("the defaults for new runs raise no bar for colors either", () => {
  show({ config: repainted });
  expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
});

test("Review lists the panes' changes and puts them back, locks kept", async () => {
  const seed = summary({
    colors: { hair: "random", bow: "random" },
    audio: { pools: { area: "shuffle" } },
  });
  const onChange = show({
    seed,
    config: {
      colors: { bow: { hex: "#112233" } },
      color_locks: ["bow"],
      place: { 7: "Item_A" },
    },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review" }));
  expect(await screen.findByText("Area pool")).toBeTruthy();
  expect(screen.getByText("Shuffle")).toBeTruthy();
  expect(screen.getByText("Not pinned")).toBeTruthy();
  fireEvent.click(
    await screen.findByRole("button", { name: "Back to This Seed" }),
  );
  await waitFor(() => expect(onChange).toHaveBeenCalled());
  const config = onChange.mock.lastCall?.[0] as FullConfig;
  expect(config.colors).toEqual({ hair: "random", bow: { hex: "#112233" } });
  expect(config.audio).toEqual({ pools: { area: "shuffle" } });
  expect(config.place).toEqual({});
});
