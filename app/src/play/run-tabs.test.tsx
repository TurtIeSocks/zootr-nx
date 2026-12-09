import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { runRow, summary, toggleDef } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useRoute.setState(ROUTE);
});

/** A run in `state`, built with `settings` once it has a seed. */
const run = (
  state: RunRow["state"],
  settings: Record<string, boolean> = {},
): RunRow =>
  runRow(
    { target: TARGET.name },
    { state, seed: state === "new" ? null : summary({ id: 4, settings }) },
  );

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;
const tab = (name: RegExp) => screen.queryByRole("tab", { name });

test("a started run has Built With alone, with Save to Favorites after it", () => {
  showRun(run("started"));
  expect(tab(/^Built With/)).toBeTruthy();
  expect(tab(/^Favorites/)).toBeNull();
  expect(screen.queryByText("New Seed")).toBeNull();
  expect(button("Save to Favorites")).toBeTruthy();
});

test("Save to Favorites keeps the run's settings, not the defaults'", async () => {
  const { saveDraft, setConfig } = showRun(run("started"), {
    draft: { settings: { x: true } },
  });
  fireEvent.click(button("Save to Favorites"));
  const dialog = await screen.findByRole("dialog", { name: "Save Favorite" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: /Name/ }), {
    target: { value: "FakeFavorite" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(setConfig).toHaveBeenCalled());
  const saved = setConfig.mock.lastCall?.[0];
  expect(saved?.favorites?.[0]).toMatchObject({
    name: "FakeFavorite",
    settings: { x: true },
  });
  // The favorites are the config's, not the run's draft.
  expect(saveDraft).not.toHaveBeenCalled();
});

test("Built With lists every changed setting, and opens a tile in place", () => {
  useConfig.setPath("schema", []);
  showRun(run("started", { x: true }), { draft: { settings: { x: true } } });
  act(() =>
    useConfig.setPath("schema", [
      toggleDef("x", { label: "X" }),
      toggleDef("y", { label: "Y" }),
    ]),
  );
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  const tile = screen.getByRole("button", { name: /^g/ });
  // A started run's tile opens in place, never to its settings page.
  expect(tile.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(tile);
  expect(tile.getAttribute("aria-expanded")).toBe("true");
  expect(within(tile).getByText("X")).toBeTruthy();
  expect(useRoute.getState().tab).toBe("Play");
});

test("Show Defaults Too lists the settings left at their defaults", () => {
  showRun(run("started", { x: true }), { draft: { settings: { x: true } } });
  act(() =>
    useConfig.setPath("schema", [
      toggleDef("x", { label: "X" }),
      toggleDef("y", { label: "Y" }),
    ]),
  );
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  const tile = screen.getByRole("button", { name: /^g/ });
  fireEvent.click(tile);
  expect(within(tile).queryByText(/^Y/)).toBeNull();
  fireEvent.click(screen.getByRole("switch", { name: "Show Defaults Too" }));
  expect(within(tile).getByText(/^Y/)).toBeTruthy();
});

test("searching Built With opens the tiles that match, and hides the rest", () => {
  showRun(run("started", { x: true, y: true }), {
    draft: { settings: { x: true, y: true } },
  });
  act(() =>
    useConfig.setPath("schema", [
      toggleDef("x", { label: "Fake Sword" }),
      toggleDef("y", { label: "Fake Shield", group: "h" }),
    ]),
  );
  act(() => useConfig.setPath("groups", [{ name: "g" }, { name: "h" }]));
  fireEvent.change(screen.getByLabelText("Search Settings"), {
    target: { value: "sword" },
  });
  const tile = screen.getByRole("button", { name: /^g/ });
  expect(tile.getAttribute("aria-expanded")).toBe("true");
  expect(within(tile).getByText(/^Fake Sword/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^h/ })).toBeNull();
});

test("Built With has the Plando and Mods tiles, and the Randomizer tab's chip", () => {
  showRun(run("started"), {
    draft: {
      place: { 1: "Item_B", 2: "Item_C" },
      overlays: [{ path: "/fake/FakeMod", on: true }],
      no_randomizer_tab: true,
    },
  });
  const plando = screen.getByRole("button", { name: /^Plando/ });
  expect(within(plando).getByText("2 pinned")).toBeTruthy();
  fireEvent.click(plando);
  expect(within(plando).getByText("2 checks pinned")).toBeTruthy();
  const mods = screen.getByRole("button", { name: /^Mods/ });
  fireEvent.click(mods);
  expect(within(mods).getByText("1 on")).toBeTruthy();
  expect(within(mods).getByText("FakeMod")).toBeTruthy();
  expect(within(mods).getByText(/Randomizer Tab/)).toBeTruthy();
});

test("a started run's Reroll asks twice, then rerolls the run", async () => {
  const reroll = vi
    .spyOn(commands, "runReroll")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  showRun(run("started"));
  expect(screen.getByText(/Same settings, new seed/)).toBeTruthy();
  fireEvent.click(button("Reroll"));
  expect(reroll).not.toHaveBeenCalled();
  fireEvent.click(button(/Really reroll/));
  await waitFor(() =>
    expect(reroll).toHaveBeenCalledWith("fake-run", expect.anything()),
  );
});

test("a run that hasn't started has no Reroll", () => {
  showRun(run("ready"));
  expect(screen.queryByRole("button", { name: "Reroll" })).toBeNull();
});
