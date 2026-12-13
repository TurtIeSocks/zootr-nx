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
import type { Favorite, RunRow } from "@/bindings";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { runRow, summary } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

/** How often the section's frame drew: it draws the run's steps with
 * itself, so a source that moves must leave them alone. */
const drawn = vi.hoisted(() => ({ frames: 0 }));
vi.mock("@/features/generate/generate-steps", async (original) => {
  const real =
    await original<typeof import("@/features/generate/generate-steps")>();
  return {
    ...real,
    GenerateSteps: (props: React.ComponentProps<typeof real.GenerateSteps>) => {
      drawn.frames++;
      return real.GenerateSteps(props);
    },
  };
});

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

const FAVORITE: Favorite = {
  name: "FakeFavorite",
  time: 1,
  settings: { x: true },
  place: {},
  colors: {},
  audio: {},
};

const section = () => within(screen.getByRole("region", { name: "Settings" }));

test("before its start a run has one Settings section, with no folders", () => {
  showRun(run("new"));
  expect(screen.queryByRole("tab")).toBeNull();
  expect(screen.queryByText("New Seed")).toBeNull();
  expect(section().getByText("From your defaults ·")).toBeTruthy();
  expect(section().getByText("0 on")).toBeTruthy();
  expect(
    section().getByRole("button", { name: "Load a favorite" }),
  ).toBeTruthy();
  expect(
    section().getByRole("button", { name: "Save as favorite" }),
  ).toBeTruthy();
});

test("settings matching a favorite say they come from it, and count what's on", () => {
  showRun(run("new"), {
    config: { favorites: [FAVORITE] },
    draft: { settings: { x: true } },
  });
  expect(section().getByText("From the favorite FakeFavorite ·")).toBeTruthy();
  expect(section().getByText("1 on", { selector: "b" })).toBeTruthy();
});

test("Load a favorite sets the run's draft, not the defaults'", async () => {
  const { saveDraft, setConfig } = showRun(run("new"), {
    config: { favorites: [FAVORITE] },
  });
  fireEvent.keyDown(
    section().getByRole("button", { name: "Load a favorite" }),
    {
      key: "Enter",
    },
  );
  fireEvent.click(
    await screen.findByRole("menuitem", { name: "FakeFavorite" }),
  );
  await waitFor(() => expect(saveDraft).toHaveBeenCalled());
  expect(saveDraft.mock.lastCall?.[0]).toBe("fake-run");
  expect(saveDraft.mock.lastCall?.[1]).toMatchObject({ settings: { x: true } });
  expect(setConfig).not.toHaveBeenCalled();
});

test("with no favorites, Load a favorite says none are saved", async () => {
  showRun(run("new"));
  fireEvent.keyDown(
    section().getByRole("button", { name: "Load a favorite" }),
    {
      key: "Enter",
    },
  );
  const none = await screen.findByRole("menuitem", { name: "None saved yet" });
  expect(none.getAttribute("aria-disabled")).toBe("true");
});

test("Save as favorite keeps the run's settings under a name", async () => {
  const { setConfig } = showRun(run("new"), {
    draft: { settings: { x: true } },
  });
  fireEvent.click(section().getByRole("button", { name: "Save as favorite" }));
  const dialog = within(await screen.findByRole("dialog"));
  fireEvent.change(dialog.getByRole("textbox", { name: "Name" }), {
    target: { value: "Mine" },
  });
  fireEvent.click(dialog.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(setConfig).toHaveBeenCalled());
  expect(setConfig.mock.lastCall?.[0].favorites?.[0]).toMatchObject({
    name: "Mine",
    settings: { x: true },
  });
});

test("the tiles go in the sidebar's order: the groups, Plando and Mods, then Cosmetics", () => {
  showRun(run("new"));
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  const tiles = section()
    .getAllByRole("button")
    .map((b) => b.textContent ?? "")
    .filter((t) => /^(g|Plando|Mods|Colors|Audio)/.test(t))
    .map((t) => t.match(/^(g|Plando|Mods|Colors|Audio)/)?.[0]);
  expect(tiles).toEqual(["g", "Plando", "Mods", "Colors", "Audio"]);
  expect(section().getByText("Cosmetics")).toBeTruthy();
  expect(section().queryByText("Extras")).toBeNull();
});

test("a tile opens its settings page, in the run", () => {
  showRun(run("ready"));
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  fireEvent.click(section().getByRole("button", { name: /^g/ }));
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "g",
    run: "fake-run",
  });
  cleanup();
  showRun(run("new"));
  fireEvent.click(section().getByRole("button", { name: /^Mods/ }));
  expect(useRoute.getState()).toMatchObject({ section: "mods" });
});

test("no gold before a seed; after it, a chip changed since the seed is new", () => {
  showRun(run("new"), { draft: { settings: { x: true } } });
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  const mark = () =>
    section().getByText("X").closest("[data-mark]")?.getAttribute("data-mark");
  expect(mark()).toBeUndefined();
  cleanup();
  showRun(run("ready", {}), { draft: { settings: { x: true } } });
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  expect(mark()).toBe("new");
  cleanup();
  showRun(run("ready", { x: true }), { draft: { settings: { x: true } } });
  act(() => useConfig.setPath("groups", [{ name: "g" }]));
  expect(mark()).toBeUndefined();
});

test("a favorite saved that the settings match redraws the source line, not the section", () => {
  showRun(run("new"), { draft: { settings: { x: true } } });
  const before = drawn.frames;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  expect(section().getByText("From your defaults ·")).toBeTruthy();
  act(() => useConfig.setPath("config.favorites", [FAVORITE]));
  expect(section().getByText("From the favorite FakeFavorite ·")).toBeTruthy();
  expect(drawn.frames - before).toBe(0);
});
