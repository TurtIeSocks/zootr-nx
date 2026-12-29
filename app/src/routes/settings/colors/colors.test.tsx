import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PaletteView } from "@/bindings";
import { type FullConfig, full } from "@/lib/config";
import { Colors as ColorsPane } from "@/routes/settings/colors/colors";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

const setConfig = vi.fn((_c: FullConfig) =>
  Promise.resolve({ status: "ok", data: [] }),
);
const readCatalog = vi.fn(async () => ({ status: "ok", data: CATALOG }));

const palette = (
  id: string,
  label: string,
  group: "link" | "gear" | "effects" | "world" | "hud",
  problem: string | null = null,
): PaletteView => ({
  id,
  label,
  group,
  vanilla: ["#40522b"],
  names: [],
  unpainted: [],
  sheets: 2,
  views: [],
  problem,
});

const CATALOG = [
  {
    ...palette("kokiri-tunic", "Kokiri Tunic", "link"),
    views: ["Adult", "Child"],
  },
  palette("leather", "Leather", "link"),
  {
    ...palette("hair", "Hair", "link"),
    vanilla: ["#bc7224", "#aa6e2e"],
    names: ["Hair", "Shade"],
  },
  palette("goron-tunic", "Goron Tunic", "link", "the dump's color differs"),
  palette("bow", "Fairy Bow", "gear"),
  {
    ...palette("hearts", "Hearts", "hud"),
    vanilla: ["#e6673d", "#ff3617"],
    names: ["Fill", "Low health"],
  },
  {
    ...palette("slashes", "Sword Slashes", "effects"),
    vanilla: ["#ffffff", "#ffffff"],
    names: ["Kokiri Sword", "Master Sword"],
    sheets: 0,
  },
  {
    ...palette("sky", "Sky", "world"),
    vanilla: ["#5aa0e8", "#f0a060"],
    names: ["Day", "Night"],
    sheets: 0,
  },
];

vi.mock("@/bindings", () => ({
  commands: {
    colorsCatalog: () => readCatalog(),
    colorsDraw: async (ids: string[]) => ({
      status: "ok",
      data: Object.fromEntries(ids.map((id) => [id, { hex: "#123456" }])),
    }),
    colorsFollow: async (_id: string, hex: string) => ({
      status: "ok",
      data: [hex, "#223344"],
    }),
    setConfig: (c: FullConfig) => setConfig(c),
  },
}));

// jsdom has no WebGL: the model stands in as its palette's name.
vi.mock("./model-view", () => ({
  ModelView: ({ palette }: { palette: PaletteView }) => (
    <p>model of {palette.id}</p>
  ),
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  cleanup();
  setConfig.mockClear();
});

function show(config: FullConfig) {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", config);
  render(<ColorsPane />);
}

const saved = () => setConfig.mock.lastCall?.[0];
/** The row named `label`, by its title (a slot may share the name). */
const within = (label: string) =>
  screen
    .getAllByText(label)
    .map((e) => e.closest("li"))
    .find(
      (li) => li?.querySelector("span")?.textContent === label,
    ) as HTMLElement;
const press = (row: string, name: string) =>
  fireEvent.click(
    [...within(row).querySelectorAll("button")].find(
      (b) => b.textContent === name || b.getAttribute("aria-label") === name,
    ) as HTMLElement,
  );

test("lists a group's palettes and saves a mode", async () => {
  show(full({}));
  expect(await screen.findByText("Kokiri Tunic")).toBeTruthy();
  expect(screen.queryByText("Fairy Bow")).toBeNull();
  press("Kokiri Tunic", "Random");
  await waitFor(() =>
    expect(saved()?.colors).toEqual({ "kokiri-tunic": "random" }),
  );
  expect(screen.getByText(/can't be painted here/)).toBeTruthy();
});

test("Reset to Defaults leaves a locked palette", async () => {
  show(
    full({
      colors: { "kokiri-tunic": "random", leather: { hex: "#ff0000" } },
      color_locks: ["leather"],
    }),
  );
  await screen.findByText("Kokiri Tunic");
  fireEvent.click(screen.getByRole("button", { name: "Reset to Defaults" }));
  await waitFor(() =>
    expect(saved()?.colors).toEqual({ leather: { hex: "#ff0000" } }),
  );
});

test("Randomize sets each unlocked palette to Random", async () => {
  show(full({ color_locks: ["bow"] }));
  await screen.findByText("Kokiri Tunic");
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }));
  await waitFor(() =>
    expect(saved()?.colors).toEqual({
      "kokiri-tunic": "random",
      leather: "random",
      hair: "random",
      hearts: "random",
      slashes: "random",
      sky: "random",
    }),
  );
});

test("shift-click Randomize draws colors now", async () => {
  show(full({}));
  await screen.findByText("Kokiri Tunic");
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }), {
    shiftKey: true,
  });
  await waitFor(() => expect(saved()?.colors?.bow).toEqual({ hex: "#123456" }));
  expect(saved()?.colors?.["goron-tunic"]).toBeUndefined();
});

test("previews need game assets", async () => {
  show(full({}));
  expect(await screen.findByText(/Turn on game assets/)).toBeTruthy();
});

test("the HUD tab previews every HUD palette on one mock HUD", async () => {
  show(full({ game: "/fake/game", game_assets: true }));
  await screen.findAllByText("Kokiri Tunic");
  const tab = screen.getByRole("tab", { name: "HUD" });
  fireEvent.mouseDown(tab);
  fireEvent.click(tab);
  expect(await screen.findByText("Hearts")).toBeTruthy();
  expect(
    screen.getByRole("img", { name: "The HUD in the picked colors" }),
  ).toBeTruthy();
  expect(screen.getByLabelText("Low health")).toBeTruthy();
  expect(screen.getByLabelText("Using magic")).toBeTruthy();
});

test("a palette with nothing to draw shows its colors by name", async () => {
  show(
    full({
      game: "/fake/game",
      game_assets: true,
      colors: { slashes: { hex: "#3050d0", split: ["#d03050"] } },
    }),
  );
  await screen.findAllByText("Kokiri Tunic");
  const tab = screen.getByRole("tab", { name: "Effects" });
  fireEvent.mouseDown(tab);
  fireEvent.click(tab);
  const colors = await screen.findByRole("list", {
    name: "Sword Slashes colors",
  });
  expect(
    [...colors.querySelectorAll("li")].map((li) => li.textContent),
  ).toEqual(["Kokiri Sword#3050d0", "Master Sword#d03050"]);
  expect(screen.queryAllByRole("img")).toEqual([]);
  expect(screen.getByText(/only shows in the game/)).toBeTruthy();
});

test("the World tab shows each sky as it fades to the horizon", async () => {
  show(full({ colors: { sky: { hex: "#3050d0", split: ["#d03050"] } } }));
  await screen.findAllByText("Kokiri Tunic");
  const tab = screen.getByRole("tab", { name: "World" });
  fireEvent.mouseDown(tab);
  fireEvent.click(tab);
  const colors = await screen.findByRole("list", { name: "Sky colors" });
  const swatches = [...colors.querySelectorAll<HTMLElement>("[aria-hidden]")];
  expect(swatches.map((s) => s.style.getPropertyValue("--sky"))).toEqual([
    "#3050d0",
    "#d03050",
  ]);
  expect(screen.getByText(/close to its color, not exactly it/)).toBeTruthy();
});

/** Opens the World tab. */
async function openWorld() {
  await screen.findAllByText("Kokiri Tunic");
  const tab = screen.getByRole("tab", { name: "World" });
  fireEvent.mouseDown(tab);
  fireEvent.click(tab);
  await screen.findByText("Season");
}

test("the World tab picks a season, above the sky", async () => {
  show(full({}));
  await openWorld();
  const rows = [...(within("Season").parentElement?.children ?? [])];
  expect(rows.indexOf(within("Season"))).toBeLessThan(
    rows.indexOf(within("Sky")),
  );
  press("Season", "Winter");
  await waitFor(() => expect(saved()?.season).toBe("winter"));
  expect(saved()?.colors).toEqual({});
  press("Season", "Reset Season");
  await waitFor(() => expect(saved()?.season).toBe("vanilla"));
});

test("Randomize covers the season, unless it's locked", async () => {
  show(full({}));
  await openWorld();
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }));
  await waitFor(() => expect(saved()?.season).toBe("random"));
  press("Season", "Lock Season");
  await waitFor(() => expect(saved()?.color_locks).toEqual(["season"]));
  press("Season", "Vanilla");
  await waitFor(() => expect(saved()?.season).toBe("vanilla"));
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }));
  await waitFor(() => expect(saved()?.colors?.sky).toBe("random"));
  expect(saved()?.season).toBe("vanilla");
});

test("a palette with a model gets a Model tab, one without keeps its texture", async () => {
  show(full({ game: "/fake/game", game_assets: true }));
  await screen.findAllByText("Kokiri Tunic");
  fireEvent.click(screen.getByRole("button", { name: "Model" }));
  expect(screen.getByText("model of kokiri-tunic")).toBeTruthy();
  fireEvent.mouseEnter(within("Leather"));
  expect(screen.queryByRole("button", { name: "Model" })).toBeNull();
});

test("Split gives each slot a picker, starting where the slots followed", async () => {
  show(full({ colors: { hair: { hex: "#3050d0" } } }));
  await screen.findByText("Kokiri Tunic");
  press("Hair", "Split");
  await waitFor(() =>
    expect(saved()?.colors).toEqual({
      hair: { hex: "#3050d0", split: ["#223344"] },
    }),
  );
});

test("Split off goes back to one color", async () => {
  show(full({ colors: { hair: { hex: "#3050d0", split: ["#223344"] } } }));
  await screen.findByText("Kokiri Tunic");
  expect(within("Hair").textContent).toContain("Shade");
  press("Hair", "Split");
  await waitFor(() =>
    expect(saved()?.colors).toEqual({ hair: { hex: "#3050d0", split: [] } }),
  );
});

test("the palettes read once, with a spinner, and open at once after", async () => {
  const config = full({ game: "/fake/once" });
  readCatalog.mockClear();
  show(config);
  expect(
    screen.getByRole("status", { name: "Reading the palettes from the game" }),
  ).toBeTruthy();
  await screen.findByText("Kokiri Tunic");
  cleanup();
  show(config);
  expect(screen.getByText("Kokiri Tunic")).toBeTruthy();
  expect(readCatalog).toHaveBeenCalledTimes(1);
});

test("Winter alone has a snowstorm, and another season drops it", async () => {
  show(full({}));
  await openWorld();
  const storm = () => screen.queryByRole("switch", { name: "Snowstorm" });
  expect(storm()).toBeNull();
  press("Season", "Winter");
  await waitFor(() => expect(storm()).not.toBeNull());
  fireEvent.click(storm() as HTMLElement);
  await waitFor(() => expect(saved()?.season).toBe("snowstorm"));
  const winter = within("Season").querySelector('[aria-pressed="true"]');
  expect(winter?.textContent).toBe("Winter");
  fireEvent.click(storm() as HTMLElement);
  await waitFor(() => expect(saved()?.season).toBe("winter"));
  press("Season", "Autumn");
  await waitFor(() => expect(saved()?.season).toBe("autumn"));
  expect(storm()).toBeNull();
});

test("the World tab hangs Christmas lights, right under the season", async () => {
  show(full({}));
  await openWorld();
  const rows = [...(within("Season").parentElement?.children ?? [])];
  expect(rows.indexOf(within("Christmas lights"))).toBe(
    rows.indexOf(within("Season")) + 1,
  );
  const lights = () => screen.getByRole("switch", { name: "Christmas lights" });
  expect(lights().getAttribute("aria-checked")).toBe("false");
  fireEvent.click(lights());
  await waitFor(() => expect(saved()?.christmas_lights).toBe(true));
  expect(saved()?.season).toBe("vanilla");
  press("Christmas lights", "Reset Christmas lights");
  await waitFor(() => expect(saved()?.christmas_lights).toBe(false));
});

test("Randomize never turns the Christmas lights on, nor off", async () => {
  show(full({ christmas_lights: true }));
  await openWorld();
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }));
  await waitFor(() => expect(saved()?.season).toBe("random"));
  expect(saved()?.christmas_lights).toBe(true);
  cleanup();
  show(full({}));
  await openWorld();
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }));
  await waitFor(() => expect(saved()?.season).toBe("random"));
  expect(saved()?.christmas_lights).toBe(false);
});
