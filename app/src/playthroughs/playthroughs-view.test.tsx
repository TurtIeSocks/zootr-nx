import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { PlaythroughsView } from "@/playthroughs/playthroughs-view";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { runRow, summary } from "@/test/fixtures";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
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
  ]);
  useConfig.setPath("config.dev_tools", devTools);
  useRuns.setState({ rows, loaded: true });
  render(<PlaythroughsView />);
}

/** The run cards' names, in order. */
const cards = () =>
  screen.getAllByRole("article").map((a) => a.querySelector("h2")?.textContent);

test("with no runs the page is one New Playthrough card and a line", () => {
  show([]);
  expect(screen.getByRole("button", { name: "New Playthrough" })).toBeTruthy();
  expect(
    screen.getByText("A playthrough is a seed with its own save."),
  ).toBeTruthy();
  expect(screen.queryAllByRole("article")).toHaveLength(0);
});

test("the page lists the runs, the most recently played first, after New Playthrough", () => {
  show([
    named("Old", { played: NOW - 9000 }),
    named("Fresh", { created: NOW }),
    named("Recent", { played: NOW - 60 }),
  ]);
  expect(cards()).toEqual(["Fresh", "Recent", "Old"]);
  const first = screen.getAllByRole("button")[0];
  expect(first?.textContent).toBe("New Playthrough");
  expect(
    screen.queryByText("A playthrough is a seed with its own save."),
  ).toBeNull();
});

test("a card names its target, version, kind and state, and a note of two lines", () => {
  show([
    named(
      "Gauntlet",
      { note: "Tuesday run", played: NOW - 2 * 3600, started: NOW - 9000 },
      { state: "started", seed: summary({ release: "1.1.1" }) },
    ),
    named("Slot", { kind: { type: "ap", file: "/a.apznx" } }, { state: "new" }),
  ]);
  const [gauntlet, slot] = screen.getAllByRole("article").map((a) => within(a));
  expect(gauntlet?.getByText("Tuesday run")).toBeTruthy();
  expect(gauntlet?.getByText("Emu 1.1.1")).toBeTruthy();
  expect(gauntlet?.getByText("Standard")).toBeTruthy();
  expect(gauntlet?.getByText("Started · played 2h ago")).toBeTruthy();
  expect(slot?.getByText("AP")).toBeTruthy();
  expect(slot?.getByText("New")).toBeTruthy();
});

test("a started run whose seed is tracked shows its checks done", () => {
  useChecks.setState((c) => ({ ...c, id: 7, done: 41, total: 112 }));
  show([
    named(
      "Gauntlet",
      { started: NOW },
      { state: "started", seed: summary({ id: 7 }) },
    ),
    named("Ready", {}, { state: "ready", seed: summary({ id: 7 }) }),
  ]);
  const [started, ready] = screen.getAllByRole("article").map((a) => within(a));
  expect(started?.getByText("41/112")).toBeTruthy();
  expect(ready?.queryByText("41/112")).toBeNull();
});

test("test runs show only with developer tools on", () => {
  const rows = [named("Mine"), named("FromCli", { test: true })];
  show(rows);
  expect(cards()).toEqual(["Mine"]);
  cleanup();
  show(rows, true);
  expect(cards()).toHaveLength(2);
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

/** Opens the menu of the card called `name`, and picks `item`. */
async function menu(name: string, item: string) {
  fireEvent.keyDown(screen.getByRole("button", { name: `${name} menu` }), {
    key: "Enter",
  });
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

test("Rename sets the run's name and note", async () => {
  const update = vi
    .spyOn(commands, "runUpdate")
    .mockResolvedValue({ status: "ok", data: named("Renamed").run });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  show([named("Gauntlet", { note: "old" })]);
  await menu("Gauntlet", "Rename");
  const dialog = await screen.findByRole("dialog", {
    name: "Rename Playthrough",
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Renamed" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "Gauntlet",
      "Renamed",
      "old",
      "Emu",
      null,
    ),
  );
});

test("Delete says it deletes the save, and asks again before it does", async () => {
  const del = vi
    .spyOn(commands, "runDelete")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  show([named("Gauntlet")]);
  await menu("Gauntlet", "Delete");
  const dialog = await screen.findByRole("dialog", {
    name: "Delete Playthrough",
  });
  expect(
    within(dialog).getByText("Delete Gauntlet and its save?"),
  ).toBeTruthy();
  const button = within(dialog).getByRole("button", { name: "Delete" });
  fireEvent.click(button);
  expect(del).not.toHaveBeenCalled();
  fireEvent.click(
    within(dialog).getByRole("button", { name: "Really delete?" }),
  );
  await waitFor(() => expect(del).toHaveBeenCalledWith("Gauntlet"));
  await act(async () => {});
});
