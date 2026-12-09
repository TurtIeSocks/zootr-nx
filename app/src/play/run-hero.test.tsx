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
import { useReport } from "@/stores/report";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

// The AP client is not under test: it would listen on the window's events.
vi.mock("@/stores/ap", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/stores/ap")>()),
  init: vi.fn(() => Promise.resolve()),
}));

beforeEach(() => {
  mockIPC(() => {});
  vi.spyOn(commands, "apState").mockResolvedValue({
    status: "offline",
    log: [],
  });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useRoute.setState(ROUTE);
});

const NOW = Math.floor(Date.now() / 1000);

/** A run on Emu in `state`, with a seed once it has one. */
const run = (
  state: RunRow["state"],
  over: Partial<RunRow["run"]> = {},
  seed = summary({ id: 4, chests: 100, changed: 80 }),
): RunRow =>
  runRow(
    { id: "fake-run", name: "FakeRun", target: TARGET.name, ...over },
    { state, seed: state === "new" ? null : seed },
  );

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

/** The card: the section the run's name heads. */
const hero = () =>
  within(
    screen.getByRole("heading", { name: "FakeRun" }).closest("section") ??
      document.body,
  );

test("a new run offers Generate, and no Play", () => {
  showRun(run("new"));
  expect(hero().getByText("Not generated yet")).toBeTruthy();
  expect(hero().getByRole("button", { name: "Generate" })).toBeTruthy();
  expect(hero().queryByRole("button", { name: "Play" })).toBeNull();
});

test("a ready run offers Play, with Generate Again beside it", () => {
  showRun(run("ready"));
  expect(hero().getByText("Ready to play")).toBeTruthy();
  expect(hero().getByRole("button", { name: "Play" })).toBeTruthy();
  expect(hero().getByRole("button", { name: "Generate Again" })).toBeTruthy();
});

test("a started run offers Play alone, and says when it was played", () => {
  showRun(run("started", { played: NOW - 2 * 3600 }));
  expect(hero().getByText("In progress · played 2h ago")).toBeTruthy();
  expect(hero().getByRole("button", { name: "Play" })).toBeTruthy();
  expect(hero().queryByRole("button", { name: /Generate/ })).toBeNull();
});

test("Generate makes the run's seed, and Play launches the run", async () => {
  const generate = vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  const view = showRun(run("new"));
  fireEvent.click(hero().getByRole("button", { name: "Generate" }));
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
  await waitFor(() => expect(useSeeds.getState().busy).toBe(false));
  view.unmount();
  const launch = vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "ok", data: run("started").run });
  showRun(run("ready"));
  fireEvent.click(hero().getByRole("button", { name: "Play" }));
  await waitFor(() =>
    expect(launch).toHaveBeenCalledWith("fake-run", expect.anything()),
  );
});

test("the card names the description, the target and its version, and the kind", () => {
  showRun(run("ready", { note: "Tuesday run" }));
  expect(hero().getByText("Tuesday run")).toBeTruthy();
  expect(hero().getByText("Emu 1.1.1")).toBeTruthy();
  expect(hero().queryByText("Archipelago")).toBeNull();
  cleanup();
  showRun(run("new", { kind: { type: "ap", file: "/f.apznx" } }));
  expect(hero().getByText("Archipelago")).toBeTruthy();
});

test("a started run says it's playing only while its game runs its seed", () => {
  showRun(run("started"));
  const target = { name: "Emu", app: true, mod_dir: true, running: true };
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [{ ...target, foreign: "Another seed" }],
    }),
  );
  expect(hero().queryByText("Playing")).toBeNull();
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [{ ...target, run: "fake-run" }],
    }),
  );
  expect(hero().getByText("Playing")).toBeTruthy();
});

test("a seed's black screen rescue opens Report a bug with where Link got stuck", () => {
  const issue = { title: "Black screen: FakeCastle", body: "Seed: #6" };
  const says = "Link got stuck at FakeCastle as child.";
  showRun(
    run("started", {}, summary({ rescues: [{ time: 100, says, issue }] })),
  );
  expect(hero().getByText(`Black screen rescue. ${says}`)).toBeTruthy();
  fireEvent.click(button("Report a bug"));
  expect(useReport.getState()).toEqual({
    open: true,
    note: `${issue.title}\n${issue.body}`,
  });
});

test("the target's notes show: a crashed hook turns back on, and a stale build says so", async () => {
  const turn = vi
    .spyOn(commands, "turnHookOn")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  showRun(run("ready"));
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [
        {
          name: "Emu",
          app: true,
          mod_dir: true,
          running: false,
          hook_off: true,
          foreign: "FakeFolder holds a seed this app didn't install",
        },
        // Another target's crash is none of this run's business.
        {
          name: "Other",
          app: true,
          mod_dir: true,
          running: false,
          hook_off: true,
        },
      ],
    }),
  );
  expect(screen.getAllByText(/last run crashed/)).toHaveLength(1);
  expect(
    screen.getByText("FakeFolder holds a seed this app didn't install"),
  ).toBeTruthy();
  fireEvent.click(button("Turn the hook back on"));
  await waitFor(() => expect(turn).toHaveBeenCalledWith("Emu"));
});

/** Picks `item` from the run's menu. */
async function menu(item: string) {
  fireEvent.keyDown(button("FakeRun menu"), { key: "Enter" });
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

test("the menu offers Change Target and Delete", async () => {
  showRun(run("ready"));
  fireEvent.keyDown(button("FakeRun menu"), { key: "Enter" });
  const items = (await screen.findAllByRole("menuitem")).map(
    (i) => i.textContent,
  );
  expect(items).toEqual(["Change Target", "Delete"]);
});

test("Change Target moves the run to another target", async () => {
  const update = vi
    .spyOn(commands, "runUpdate")
    .mockResolvedValue({ status: "ok", data: run("ready").run });
  showRun(run("ready", { note: "keep" }), {
    config: {
      targets: [TARGET, { name: "Native", app: "/b", mod_dir: "/n" }],
    },
  });
  await menu("Change Target");
  const dialog = await screen.findByRole("dialog", { name: "Change Target" });
  expect(
    within(dialog)
      .getByRole("button", { name: "Save" })
      .hasAttribute("disabled"),
  ).toBe(true);
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Target" }), {
    target: { value: "Native" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "fake-run",
      "FakeRun",
      "keep",
      "Native",
      null,
    ),
  );
});

test("a started run moves only to a target of its game version", async () => {
  showRun(run("started"), {
    config: {
      targets: [
        { ...TARGET, release: "1.1.1" },
        { name: "Same", app: "/b", mod_dir: "/n", release: "1.1.1" },
        { name: "Base", app: "/c", mod_dir: "/o", release: "1.0.0" },
      ],
    },
  });
  await menu("Change Target");
  const dialog = await screen.findByRole("dialog", { name: "Change Target" });
  const names = within(dialog)
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(names).toEqual(["Emu", "Same"]);
});

test("Delete asks twice, deletes the run with its save, and leaves it", async () => {
  const del = vi
    .spyOn(commands, "runDelete")
    .mockResolvedValue({ status: "ok", data: null });
  showRun(run("ready"));
  await menu("Delete");
  const dialog = await screen.findByRole("dialog", {
    name: "Delete Playthrough",
  });
  expect(within(dialog).getByText("Delete FakeRun and its save?")).toBeTruthy();
  fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  expect(del).not.toHaveBeenCalled();
  fireEvent.click(
    within(dialog).getByRole("button", { name: "Really delete?" }),
  );
  await waitFor(() => expect(del).toHaveBeenCalledWith("fake-run"));
  await waitFor(() => expect(useRoute.getState().run).toBeNull());
});
