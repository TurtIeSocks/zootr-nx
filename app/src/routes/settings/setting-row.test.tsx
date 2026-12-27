import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { SettingDef } from "@/bindings";
import { useConfig } from "@/stores/config";
import { useUi } from "@/stores/ui";
import { choice, saved, schema, show, toggle } from "@/test/settings-view";

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
  useUi.setPath("settings", { closed: [], reset: "defaults", picks: {} });
});

test("a toggle renders a switch at its value", () => {
  const onChange = show();
  const forest = screen.getByRole("switch", { name: "Open forest" });
  expect(forest.getAttribute("aria-checked")).toBe("false");
  expect(
    screen
      .getByRole("switch", { name: "Skip the intro" })
      .getAttribute("aria-checked"),
  ).toBe("true");
  expect(screen.queryByText("Not in this group")).toBeNull();
  fireEvent.click(forest);
  expect(saved(onChange)).toEqual({ "open-forest": true });
});

test("a two-option choice is a segmented control", () => {
  const onChange = show();
  const size = screen.getByRole("group", { name: "Chest size" });
  const small = within(size).getByRole("button", { name: "All small" });
  expect(
    within(size)
      .getByRole("button", { name: "Vanilla" })
      .getAttribute("aria-pressed"),
  ).toBe("true");
  fireEvent.click(small);
  expect(saved(onChange)).toEqual({ "chest-size": "all small" });
});

test("a two-option choice with a base game pick is a switch for the change", () => {
  const trials = choice(
    "trials",
    "Skip trials",
    ["All six", "Done"],
    "All six",
  );
  const onChange = show({ defs: [trials] });
  const skip = screen.getByRole("switch", { name: "Skip trials" });
  expect(skip.getAttribute("aria-checked")).toBe("false");
  expect(screen.queryByRole("group", { name: "Skip trials" })).toBeNull();
  fireEvent.click(skip);
  expect(saved(onChange)).toEqual({ trials: "done" });
});

test("a switch choice shows on at its change, and turns back to the base game", () => {
  const trials = choice(
    "trials",
    "Skip trials",
    ["All six", "Done"],
    "All six",
  );
  const onChange = show({ defs: [trials], settings: { trials: "done" } });
  const skip = screen.getByRole("switch", { name: "Skip trials" });
  expect(skip.getAttribute("aria-checked")).toBe("true");
  fireEvent.click(skip);
  expect(saved(onChange)).toEqual({ trials: "all six" });
});

test("a number is a slider and a box that saves on its steps", () => {
  const price: SettingDef = {
    ...toggle("scrub-price-fixed", "Scrub fixed price"),
    kind: { type: "number", default: 40, min: 0, max: 1000, step: 5 },
  };
  const onChange = show({ defs: [...schema, price] });
  expect(screen.getByRole("slider").getAttribute("aria-valuenow")).toBe("40");
  const box = screen.getByRole("spinbutton");
  expect((box as HTMLInputElement).value).toBe("40");
  // Typing saves nothing until the box is left, then lands on a step.
  fireEvent.change(box, { target: { value: "43" } });
  expect(saved(onChange)).toBeUndefined();
  fireEvent.blur(box);
  expect(saved(onChange)).toEqual({ "scrub-price-fixed": 45 });
});

test("a number box puts back its value when left empty", () => {
  const price: SettingDef = {
    ...toggle("scrub-price-fixed", "Scrub fixed price"),
    kind: { type: "number", default: 40, min: 0, max: 1000, step: 5 },
  };
  const onChange = show({ defs: [...schema, price] });
  const box = screen.getByRole("spinbutton");
  fireEvent.change(box, { target: { value: "" } });
  fireEvent.blur(box);
  expect((box as HTMLInputElement).value).toBe("40");
  expect(saved(onChange)).toBeUndefined();
});

test("three short peers are segmented", () => {
  const ages = choice("age", "Age", ["Child", "Adult", "Random"]);
  show({ defs: [ages] });
  const group = screen.getByRole("group", { name: "Age" });
  expect(within(group).getAllByRole("button")).toHaveLength(3);
  expect(screen.queryByRole("combobox", { name: "Age" })).toBeNull();
});

test("a choice of four or more is a select", () => {
  show();
  const hints = screen.getByRole("combobox", { name: "Gossip stones" });
  expect(hints.textContent).toContain("None");
  expect(screen.queryByRole("group", { name: "Gossip stones" })).toBeNull();
});

test("a setting greys out while the toggle it needs, in another section, is off", () => {
  const shops = toggle("shops", "Shopsanity");
  const slots = {
    ...choice("slots", "Shop slots", ["One", "All"]),
    requires: [{ id: "shops", not: null, is: null, holds: null }],
    section: "Fake other section",
  };
  show({ defs: [shops, slots] });
  const one = () => screen.getByRole("button", { name: "One" });
  expect(one().hasAttribute("disabled")).toBe(true);
  expect(screen.getByText(/Needs/).textContent).toBe(
    "Needs Shopsanity on first",
  );
  cleanup();
  show({ defs: [shops, slots], settings: { shops: true } });
  expect(one().hasAttribute("disabled")).toBe(false);
  expect(screen.queryByText(/Needs/)).toBeNull();
});

test("a setting that needs a randomizer says so until there is one", () => {
  const chests = { ...toggle("chests", "Fake chests"), randomizes: true };
  const packs = {
    ...choice("packs", "Fake packs", ["One", "All"]),
    also: [{ id: "randomizer", not: null, is: null, holds: null }],
  };
  show({ defs: [chests, packs] });
  expect(screen.getByText(/Needs/).textContent).toBe("Needs a randomizer");
  cleanup();
  show({ defs: [chests, packs], settings: { chests: true } });
  expect(screen.queryByText(/Needs/)).toBeNull();
});

test("a setting greys out while the choice it needs, in another section, sits at a pick", () => {
  const fort = choice("fort", "Fake Fort", ["Normal", "Fast", "Freed"]);
  const keys = {
    ...choice("keys", "Fake Keys", ["Vanilla", "Rings"]),
    requires: [{ id: "fort", not: "freed", is: null, holds: null }],
    section: "Fake other section",
  };
  const rings = () => screen.getByRole("button", { name: "Rings" });
  show({ defs: [fort, keys], settings: { fort: "freed", keys: "rings" } });
  expect(rings().hasAttribute("disabled")).toBe(true);
  expect(rings().getAttribute("aria-pressed")).toBe("false");
  expect(screen.getByText(/Off with/).textContent).toBe(
    "Off with Fake Fort: Freed",
  );
  cleanup();
  show({ defs: [fort, keys], settings: { fort: "fast", keys: "rings" } });
  expect(rings().hasAttribute("disabled")).toBe(false);
  expect(rings().getAttribute("aria-pressed")).toBe("true");
  expect(screen.queryByText(/Off with/)).toBeNull();
});

test("a pick greys out until another choice sits at one of the picks it needs", () => {
  const keys = choice("keys", "Fake Keys", ["Vanilla", "Rings", "Mixed"]);
  const bosses = choice("bosses", "Fake Bosses", ["Vanilla", "Ringed"]);
  const pick = bosses.kind.type === "choice" && bosses.kind.options[1];
  if (!pick) throw new Error("no second pick");
  pick.requires = ["rings", "mixed"].map((is) => ({
    id: "keys",
    not: null,
    is,
    holds: null,
  }));
  const ringed = () => screen.getByRole("button", { name: "Ringed" });
  show({ defs: [keys, bosses] });
  expect(ringed().hasAttribute("disabled")).toBe(true);
  expect(screen.getByText(/Needs/).textContent).toBe(
    "Ringed: Needs one of: Fake Keys: Rings, or Fake Keys: Mixed",
  );
  for (const at of ["rings", "mixed"]) {
    cleanup();
    show({ defs: [keys, bosses], settings: { keys: at } });
    expect(ringed().hasAttribute("disabled")).toBe(false);
    expect(screen.queryByText(/Needs/)).toBeNull();
  }
});

test("a toggle whose requirement is unmet shows off, and keeps its value", () => {
  const shops = toggle("shops", "Shopsanity");
  const prices = {
    ...toggle("prices", "Cheap prices"),
    requires: [{ id: "shops", not: null, is: null, holds: null }],
    section: "Fake other section",
  };
  const settings = { prices: true };
  const cheap = () => screen.getByRole("switch", { name: "Cheap prices" });
  show({ defs: [shops, prices], settings });
  expect(cheap().getAttribute("aria-checked")).toBe("false");
  expect(cheap().hasAttribute("disabled")).toBe(true);
  expect(useConfig.getState().config.settings.prices).toBe(true);
  cleanup();
  // With Shopsanity on, the stored value is back.
  show({ defs: [shops, prices], settings: { ...settings, shops: true } });
  expect(cheap().getAttribute("aria-checked")).toBe("true");
  expect(cheap().hasAttribute("disabled")).toBe(false);
});

test("a choice whose requirement is unmet shows no pick, and keeps its value", () => {
  const shops = toggle("shops", "Shopsanity");
  const size = {
    ...choice("size", "Size", ["Small", "Big"]),
    requires: [{ id: "shops", not: null, is: null, holds: null }],
    section: "Fake other section",
  };
  const hints = {
    ...choice("hints", "Gossip stones", [
      "None",
      "Way",
      "Items",
      "Junk",
      "All",
    ]),
    requires: [{ id: "shops", not: null, is: null, holds: null }],
    section: "Fake other section",
  };
  const settings = { size: "big", hints: "items" };
  show({ defs: [shops, size, hints], settings });
  const big = () => screen.getByRole("button", { name: "Big" });
  const select = () => screen.getByRole("combobox");
  expect(big().getAttribute("aria-pressed")).toBe("false");
  expect(select().textContent).toBe("Off");
  expect(useConfig.getState().config.settings).toMatchObject(settings);
  cleanup();
  // With Shopsanity on, the stored picks are back.
  show({ defs: [shops, size, hints], settings: { ...settings, shops: true } });
  expect(big().getAttribute("aria-pressed")).toBe("true");
  expect(select().textContent).toBe("Items");
});

test("a setting hides while what it needs, in its own section, is off", () => {
  const shops = toggle("shops", "Shopsanity");
  const slots = {
    ...choice("slots", "Shop slots", ["One", "All"]),
    requires: [{ id: "shops", not: null, is: null, holds: null }],
  };
  const settings = { slots: "all" };
  show({ defs: [shops, slots], settings });
  // Folded away but still mounted: out of reach, not out of the page.
  expect(screen.queryByRole("button", { name: "One" })).toBeNull();
  const row = screen.getByText("Shop slots").closest("[inert]");
  expect(row?.getAttribute("aria-hidden")).toBe("true");
  expect(useConfig.getState().config.settings).toMatchObject(settings);
  cleanup();
  show({ defs: [shops, slots], settings: { ...settings, shops: true } });
  expect(
    screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed"),
  ).toBe("true");
});
