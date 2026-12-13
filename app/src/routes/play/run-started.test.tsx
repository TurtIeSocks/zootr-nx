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
import { commands, type Moment, type RunRow } from "@/bindings";
import { forgetProgress } from "@/features/runs/progress";
import { row as checkRow } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary, toggleDef } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  forgetProgress();
  useRoute.setState(ROUTE);
  useChecks.setState({ id: null, rows: [] });
});

/** A started run of seed 4, built with `settings`, launched three times. */
const run = (settings: Record<string, boolean> = {}): RunRow =>
  runRow(
    { target: TARGET.name, seed: "4", started: 1, launches: 3 },
    { state: "started", seed: summary({ id: 4, settings }) },
  );

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;
const region = (name: string) => within(screen.getByRole("region", { name }));

/** A check moment, found at `time`. */
const found = (hash: string, time: number | null): Moment => ({
  time,
  what: {
    kind: "check",
    hash,
    name: `Spot ${hash}`,
    area_name: "Area",
    item_name: `Item ${hash}`,
    got: { kind: "trap" },
  },
});

/** Opens the run's View, with groups g and h in the schema. */
function view(settings: Record<string, boolean>) {
  const shown = showRun(run(settings), { draft: { settings } });
  act(() =>
    useConfig.setPath("schema", [
      toggleDef("x", { label: "Fake Sword" }),
      toggleDef("y", { label: "Fake Shield", group: "h" }),
    ]),
  );
  act(() => useConfig.setPath("groups", [{ name: "g" }, { name: "h" }]));
  fireEvent.click(region("Settings").getByRole("button", { name: "View" }));
  return shown;
}

test("a launch from a started run's own page lists its steps there, not in a toast", () => {
  const row = run();
  showRun(row);
  act(() => {
    useSeeds.setPath("steps", {
      rows: [{ step: "installing", detail: "", started: 0, secs: null }],
      end: null,
      secs: 0,
      of: { run: row.run.id, working: "Starting" },
    });
    useSeeds.setPath("generating", true);
  });
  expect(screen.getByRole("list", { name: "Steps" })).toBeTruthy();
  expect(useSeeds.getState().listed).toContain(row.run.id);
  act(() => useSeeds.setPath("generating", false));
});

test("the tiles show the run's progress from its last save, and its sessions", async () => {
  const progress = vi.spyOn(commands, "runProgress").mockResolvedValue({
    status: "ok",
    data: { found: 214, total: 1709, rewards: 3, songs: 6, played: 11_520 },
  });
  showRun(run());
  expect(await region("Checks").findByText("214")).toBeTruthy();
  expect(region("Checks").getByText("of 1,709")).toBeTruthy();
  expect(region("Dungeon rewards").getByText("of 9")).toBeTruthy();
  expect(region("Dungeon rewards").getByText("3")).toBeTruthy();
  expect(region("Songs").getByText("6")).toBeTruthy();
  expect(region("Played").getByText("3 h 12 m")).toBeTruthy();
  expect(region("Played").getByText("3 sessions")).toBeTruthy();
  expect(progress).toHaveBeenCalledWith("fake-run");
});

test("Latest finds lists the last five checks, newest first, and leads to the Timeline", async () => {
  vi.spyOn(commands, "timeline").mockResolvedValue({
    status: "ok",
    data: {
      untimed: [found("a", null)],
      moments: [
        found("b", 1),
        { time: 2, what: { kind: "area", area_name: "Field", age: null } },
        found("c", 3),
        found("d", 4),
        found("e", 5),
        found("f", 6),
      ],
    },
  });
  showRun(run());
  const list = await screen.findByRole("list", { name: "Latest finds" });
  await waitFor(() =>
    expect(within(list).getAllByRole("listitem")).toHaveLength(5),
  );
  const items = within(list)
    .getAllByText(/^Item /)
    .map((i) => i.textContent);
  expect(items).toEqual(["Item f", "Item e", "Item d", "Item c", "Item b"]);
  fireEvent.click(button("Timeline"));
  expect(useRoute.getState().tab).toBe("Timeline");
});

test("the shortcuts count the checks left and in logic, and open their pages", () => {
  showRun(run());
  act(() =>
    useChecks.setState({
      id: 4,
      rows: [
        checkRow("1", "A", "One", { checked: true, status: "done" }),
        checkRow("2", "A", "Two", { status: "in_logic" }),
        checkRow("3", "A", "Three"),
      ],
    }),
  );
  const jumps = within(screen.getByRole("navigation", { name: "Jump to" }));
  expect(jumps.getByText("2 left · 1 in logic now")).toBeTruthy();
  expect(jumps.getByText("Hidden until you open it")).toBeTruthy();
  fireEvent.click(jumps.getByRole("button", { name: /^Map/ }));
  expect(useRoute.getState().tab).toBe("Map");
});

test("Settings locked's View opens what it was built with in place, read only", () => {
  view({ x: true });
  const settings = region("Settings");
  expect(settings.getByText("Settings locked")).toBeTruthy();
  const tile = settings.getByRole("button", { name: /^g/ });
  expect(tile.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(tile);
  expect(tile.getAttribute("aria-expanded")).toBe("true");
  expect(within(tile).getByText("Fake Sword")).toBeTruthy();
  // Nothing to change it with, and no tile leaves for its page.
  expect(settings.queryByRole("checkbox")).toBeNull();
  expect(settings.queryByText("Load a favorite")).toBeNull();
  expect(useRoute.getState().tab).toBe("Play");
  fireEvent.click(settings.getByRole("button", { name: "Hide" }));
  expect(settings.queryByRole("button", { name: /^g/ })).toBeNull();
});

test("View's Show Defaults Too lists the settings left at their defaults", () => {
  view({ x: true });
  const tile = region("Settings").getByRole("button", { name: /^g/ });
  fireEvent.click(tile);
  expect(within(tile).queryByText(/^Fake Shield/)).toBeNull();
  fireEvent.click(screen.getByRole("switch", { name: "Show Defaults Too" }));
  expect(screen.getByText(/^Fake Shield/)).toBeTruthy();
});

test("searching View opens the tiles that match, and hides the rest", () => {
  view({ x: true, y: true });
  fireEvent.change(screen.getByLabelText("Search Settings"), {
    target: { value: "sword" },
  });
  const tile = screen.getByRole("button", { name: /^g/ });
  expect(tile.getAttribute("aria-expanded")).toBe("true");
  expect(within(tile).getByText(/^Fake Sword/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^h/ })).toBeNull();
});

test("New playthrough with these opens the dialog from this run", async () => {
  showRun(run());
  fireEvent.click(
    region("Settings").getByRole("button", {
      name: "New playthrough with these",
    }),
  );
  expect(await screen.findByRole("dialog")).toBeTruthy();
});

/** Picks `item` from the run's menu. */
async function menu(item: string) {
  fireEvent.keyDown(button("FakeRun menu"), { key: "Enter" });
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

test("Change seed warns a started run once, in its dialog, then changes the seed", async () => {
  const reroll = vi
    .spyOn(commands, "runReroll")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  showRun(run());
  await menu("Change seed…");
  const dialog = await screen.findByRole("dialog", { name: "Change seed" });
  expect(within(dialog).getByText(/This wipes the save/)).toBeTruthy();
  fireEvent.click(within(dialog).getByRole("button", { name: "Change seed" }));
  await waitFor(() =>
    expect(reroll).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
});

test("Open save folder shows the run's save folder", async () => {
  const reveal = vi
    .spyOn(commands, "runReveal")
    .mockResolvedValue({ status: "ok", data: null });
  showRun(run());
  await menu("Open save folder");
  expect(reveal).toHaveBeenCalledWith("fake-run");
});

test("the started page has no Reroll card and no Built With tab", () => {
  showRun(run());
  expect(screen.queryByText(/Same settings, new seed/)).toBeNull();
  expect(screen.queryByRole("tab", { name: /^Built With/ })).toBeNull();
});
