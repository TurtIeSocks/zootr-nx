import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { forgetProgress } from "@/features/runs/progress";
import { ContinueCard } from "@/routes/playthroughs/continue-card";
import { PlaythroughRow } from "@/routes/playthroughs/playthrough-row";
import { Playthroughs } from "@/routes/playthroughs/playthroughs";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { runRow, summary } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  forgetProgress();
});

const NOW = Math.floor(Date.now() / 1000);

/** A run on Emu, called `name`. */
const named = (
  name: string,
  over: Partial<RunRow["run"]> = {},
  patch: Partial<RunRow> = {},
) => runRow({ id: name, name, target: "Emu", ...over }, patch);

function show(rows: RunRow[], devTools = false) {
  useConfig.setPath("config.game", "/oot.nup");
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
    { name: "Native", app: "/b", mod_dir: "/n" },
  ]);
  useConfig.setPath("config.dev_tools", devTools);
  useRuns.setState({ rows, loaded: true });
  return render(<Playthroughs />);
}

/** The rows' names, in page order. */
const rowNames = () =>
  screen.getAllByRole("article").map((a) => a.querySelector("h2")?.textContent);

/** The groups' headings, in page order. */
const groups = () =>
  screen
    .queryAllByRole("heading", { level: 3 })
    .map((h) => h.textContent?.replace(/\d+$/, ""));

const started = (name: string, played: number, extra = {}) =>
  named(name, { played, started: played, ...extra }, { state: "started" });

test("with no runs the page is PlaythroughsEmpty: three steps, New playthrough and Review defaults", () => {
  show([]);
  expect(
    screen.getByRole("heading", { name: "Start your first playthrough" }),
  ).toBeTruthy();
  for (const step of ["Pick settings", "Generate", "Play"])
    expect(screen.getByText(step)).toBeTruthy();
  expect(
    screen.getAllByRole("button", { name: "New playthrough" }),
  ).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Review defaults" })).toBeTruthy();
  expect(screen.queryAllByRole("article")).toHaveLength(0);
});

test("Review defaults opens the first Defaults page", () => {
  useRoute.setState({ ...ROUTE, tab: "Play", run: "x" });
  show([]);
  fireEvent.click(screen.getByRole("button", { name: "Review defaults" }));
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    run: null,
  });
});

test("the head says what a playthrough is and offers New playthrough", () => {
  show([named("Fresh")]);
  expect(screen.getByText("Each one is a seed with its own save")).toBeTruthy();
  expect(screen.getByRole("button", { name: "New playthrough" })).toBeTruthy();
});

test("runs group by state: In progress by last played, Ready to play, Not generated yet newest first", () => {
  show([
    named("NewOld", { created: NOW - 500 }),
    started("Old", NOW - 9000),
    named("Ready", { created: NOW - 100 }, { state: "ready", seed: summary() }),
    named("NewFresh", { created: NOW }),
    started("Recent", NOW - 60),
  ]);
  expect(groups()).toEqual([
    "In progress",
    "Ready to play",
    "Not generated yet",
  ]);
  expect(rowNames()).toEqual(["Recent", "Old", "Ready", "NewFresh", "NewOld"]);
});

test("a group with no runs isn't shown", () => {
  show([named("OnlyNew")]);
  expect(groups()).toEqual(["Not generated yet"]);
});

test("Continue is hidden until something has been played", () => {
  show([
    named("Ready", {}, { state: "ready", seed: summary() }),
    named("Fresh"),
  ]);
  expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
  expect(screen.queryByText(/^Continue/)).toBeNull();
});

test("Continue is the run played last, and launches it", async () => {
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  const launch = vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "ok", data: named("Recent").run });
  show([started("Old", NOW - 9000), started("Recent", NOW - 60)]);
  const card = screen.getByRole("region", { name: "Continue" });
  expect(within(card).getByText("Recent")).toBeTruthy();
  expect(within(card).getByText(/Continue · played/)).toBeTruthy();
  fireEvent.click(within(card).getByRole("button", { name: "Continue" }));
  await waitFor(() => expect(launch).toHaveBeenCalled());
  expect(launch.mock.calls[0]?.[0]).toBe("Recent");
  await act(async () => {});
});

test("a row names its description, or says it comes from the defaults", () => {
  show([
    named("Gauntlet", { note: "Tuesday run\nmore" }),
    named("Plain", { created: NOW - 5 }),
  ]);
  const [plain, gauntlet] = screen
    .getAllByRole("article")
    .map((a) => within(a));
  expect(gauntlet?.getByText("Tuesday run")).toBeTruthy();
  expect(plain?.getByText("From your defaults")).toBeTruthy();
});

test("a row without a seed offers Generate, one with a seed shows its glyphs", () => {
  show([
    named("NoSeed", { created: NOW }),
    named(
      "Seeded",
      { created: NOW - 5 },
      { state: "ready", seed: summary({ icons: ["Leaf", "Moon"] }) },
    ),
  ]);
  const [seeded, noSeed] = screen.getAllByRole("article").map((a) => within(a));
  expect(noSeed?.getByText("Generate")).toBeTruthy();
  expect(seeded?.queryByText("Generate")).toBeNull();
  expect(seeded?.getByRole("img", { name: "Leaf, Moon" })).toBeTruthy();
});

test("only an Archipelago run carries a badge", () => {
  show([
    named("Plain", { created: NOW }),
    named("Slot", { kind: { type: "ap", file: "/a.apznx" } }),
  ]);
  const [plain, slot] = screen.getAllByRole("article").map((a) => within(a));
  expect(plain?.queryByText("Standard")).toBeNull();
  expect(plain?.queryByText("Archipelago")).toBeNull();
  expect(slot?.getByText("Archipelago")).toBeTruthy();
});

test("the target shows on rows only when the runs use more than one", () => {
  show([named("A"), named("B")]);
  expect(screen.queryByText("Emu")).toBeNull();
  cleanup();
  show([named("A"), named("B", { target: "Native" })]);
  expect(screen.getByText("Emu")).toBeTruthy();
  expect(screen.getByText("Native")).toBeTruthy();
});

test("a started row without progress shows when it was played and no ring", () => {
  show([started("Gauntlet", NOW - 2 * 3600)]);
  const row = within(screen.getByRole("article"));
  expect(row.getByText("2h ago")).toBeTruthy();
  expect(row.queryByRole("img", { name: /checks$/ })).toBeNull();
});

test("a row whose save is read shows its ring and checks", async () => {
  vi.spyOn(commands, "runProgress").mockResolvedValue({
    status: "ok",
    data: { found: 214, total: 1709, rewards: 3, songs: 6, played: 11_520 },
  });
  const row = started("Gauntlet", NOW - 60);
  useRuns.setState({ rows: [row], loaded: true });
  render(<PlaythroughRow id={row.run.id} showTarget={false} />);
  expect(
    await screen.findByRole("img", { name: "214 of 1709 checks" }),
  ).toBeTruthy();
  expect(screen.getByText("214 of 1,709")).toBeTruthy();
});

test("Continue whose save is read shows its ring, checks and time played", async () => {
  vi.spyOn(commands, "runProgress").mockResolvedValue({
    status: "ok",
    data: {
      found: 214,
      total: 1709,
      rewards: 3,
      songs: 6,
      played: 3 * 3600 + 12 * 60,
    },
  });
  render(<ContinueCard row={started("Gauntlet", NOW - 60)} />);
  expect(
    (await screen.findByRole("img", { name: "214 of 1709 checks" }))
      .textContent,
  ).toBe("13%");
  expect(screen.getByText("214 of 1,709 checks")).toBeTruthy();
  expect(screen.getByText("3 h 12 m played")).toBeTruthy();
});

test("a click on the Continue card opens its run, and Continue only launches it", async () => {
  const launch = vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  useRoute.setState({ ...ROUTE, tab: "Play", run: null });
  render(<ContinueCard row={started("Gauntlet", NOW - 60)} />);
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  await waitFor(() => expect(launch).toHaveBeenCalled());
  expect(useRoute.getState().run).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Open Gauntlet" }));
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "Gauntlet" });
});

test("Continue without progress says Last played and no numbers", () => {
  render(<ContinueCard row={started("Gauntlet", NOW - 60)} />);
  expect(screen.getByText(/^Last played/)).toBeTruthy();
  expect(screen.queryByRole("img", { name: /checks$/ })).toBeNull();
});

test("test runs show only with developer tools on", () => {
  const rows = [named("Mine"), named("FromCli", { test: true })];
  show(rows);
  expect(rowNames()).toEqual(["Mine"]);
  cleanup();
  show(rows, true);
  expect(rowNames()).toHaveLength(2);
});

test("a click opens the run on Play", () => {
  show([named("Gauntlet")]);
  useRoute.setState({ ...ROUTE, tab: "Settings", section: "Shuffles" });
  fireEvent.click(
    screen
      .getByRole("heading", { name: "Gauntlet" })
      .closest("button") as Element,
  );
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "Gauntlet" });
});

test("New playthrough opens the dialog", async () => {
  show([named("Gauntlet")]);
  fireEvent.click(screen.getByRole("button", { name: "New playthrough" }));
  expect(await screen.findByRole("dialog")).toBeTruthy();
});

/** Opens the menu of the card called `name`, and picks `item`. */
async function menu(name: string, item: string) {
  fireEvent.keyDown(screen.getByRole("button", { name: `${name} menu` }), {
    key: "Enter",
  });
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

test("Delete says it deletes the save, and its dialog is the one ask", async () => {
  const del = vi
    .spyOn(commands, "runDelete")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  show([named("Gauntlet")]);
  await menu("Gauntlet", "Delete…");
  const dialog = await screen.findByRole("dialog", {
    name: "Delete Playthrough",
  });
  expect(
    within(dialog).getByText("Delete Gauntlet and its save?"),
  ).toBeTruthy();
  fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(del).toHaveBeenCalledWith("Gauntlet"));
  await act(async () => {});
});

/** Says a mod is installed, and whether a game runs. */
function installed(running = false) {
  useSeeds.setPath("history", {
    installed: summary({ id: 4 }),
    entries: [],
    ap_refresh: false,
  });
  useSeeds.setPath("status", {
    game: true,
    targets: running ? [{ name: "Emu", running: true } as never] : [],
  });
}

const restore = () =>
  screen.getByRole("button", { name: "Restore vanilla game" });

test("Restore vanilla game sits beside New playthrough and asks before it takes the mod off", async () => {
  const uninstall = vi
    .spyOn(commands, "uninstall")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  installed();
  show([named("Gauntlet")]);
  const head = restore().parentElement as HTMLElement;
  expect(
    within(head).getByRole("button", { name: "New playthrough" }),
  ).toBeTruthy();
  fireEvent.click(restore());
  const dialog = within(await screen.findByRole("dialog"));
  expect(dialog.getByText(/saves stay as they are/i)).toBeTruthy();
  expect(uninstall).not.toHaveBeenCalled();
  fireEvent.click(dialog.getByRole("button", { name: "Restore vanilla game" }));
  await waitFor(() => expect(uninstall).toHaveBeenCalledOnce());
});

test("Cancel leaves the mod on", async () => {
  const uninstall = vi.spyOn(commands, "uninstall");
  installed();
  show([named("Gauntlet")]);
  fireEvent.click(restore());
  const dialog = within(await screen.findByRole("dialog"));
  fireEvent.click(dialog.getByRole("button", { name: "Cancel" }));
  expect(uninstall).not.toHaveBeenCalled();
});

test("Restore vanilla game is absent with nothing installed, and waits while a game runs", () => {
  useSeeds.setPath("history", {
    installed: null,
    entries: [],
    ap_refresh: false,
  });
  show([named("Gauntlet")]);
  expect(
    screen.queryByRole("button", { name: "Restore vanilla game" }),
  ).toBeNull();
  cleanup();
  installed(true);
  show([named("Gauntlet")]);
  expect(restore().getAttribute("aria-disabled")).toBe("true");
});

test("the question is closed again when the page is left and come back to", async () => {
  useShell.setState({}, true);
  installed();
  const first = show([named("Gauntlet")]);
  fireEvent.click(restore());
  await screen.findByRole("dialog");
  first.unmount();
  show([named("Gauntlet")]);
  expect(screen.queryByRole("dialog")).toBeNull();
});
