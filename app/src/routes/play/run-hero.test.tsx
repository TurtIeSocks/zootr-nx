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

/** The steps in the hero's foot, each as its name and state. */
const steps = () =>
  within(hero().getByRole("list", { name: "Steps" }))
    .getAllByRole("listitem")
    .filter((li) => li.dataset.state)
    .map((li) => `${li.dataset.state} ${li.textContent}`);

test("a new run offers Generate with its menu, and the Generate step is now", async () => {
  showRun(run("new", { created: NOW }));
  expect(hero().getByText("Not generated yet")).toBeTruthy();
  expect(hero().getByRole("button", { name: "Generate" })).toBeTruthy();
  expect(hero().queryByRole("button", { name: "Play" })).toBeNull();
  expect(hero().queryByRole("textbox", { name: "Seed" })).toBeNull();
  expect(hero().getByText(/^Created today at /)).toBeTruthy();
  expect(steps()).toEqual([
    "done Settingsfrom your defaults",
    "now 2Generate",
    "next 3Play",
  ]);
  expect(
    hero().getByText("Settings stay open until you first play"),
  ).toBeTruthy();
  fireEvent.keyDown(button("More ways to generate"), { key: "Enter" });
  const items = (await screen.findAllByRole("menuitem")).map(
    (i) => i.textContent,
  );
  expect(items).toEqual(["Generate with a seed…", "Paste a share code…"]);
});

test("a ready run offers Generate again then Play, with the share code and the checks shuffled", () => {
  showRun(run("ready"));
  expect(hero().getByText("Ready to play")).toBeTruthy();
  const names = hero()
    .getAllByRole("button")
    .map((b) => b.textContent);
  expect(names.indexOf("Play")).toBeGreaterThan(
    names.indexOf("Generate again"),
  );
  expect(
    hero().queryByRole("button", { name: "More ways to generate" }),
  ).toBeNull();
  expect(
    hero().getByRole("button", { name: "Copy the share code" }),
  ).toBeTruthy();
  expect(steps()).toEqual([
    "done Settings",
    expect.stringMatching(/^done Generate/),
    "now 3Play",
  ]);
  expect(hero().getByText("80 of 100 checks changed")).toBeTruthy();
});

test("a started run offers Continue alone, says when it was played, and has no steps", () => {
  showRun(run("started", { played: NOW - 2 * 3600 }));
  expect(hero().getByText("In progress · played 2h ago")).toBeTruthy();
  expect(hero().getByRole("button", { name: "Continue" })).toBeTruthy();
  expect(hero().queryByRole("button", { name: /Generate/ })).toBeNull();
  expect(hero().queryByRole("list", { name: "Steps" })).toBeNull();
});

test("the gold note shows only on a ready run with settings changed since its seed", () => {
  const seed = summary({ id: 4, settings: {} });
  const note = () => hero().queryByText(/since this seed/);
  showRun(run("ready", {}, seed));
  expect(note()).toBeNull();
  cleanup();
  showRun(run("ready", {}, seed), { draft: { settings: { x: true } } });
  expect(note()?.textContent).toBe(
    "1 setting changed since this seed. Play uses the seed as it is; generate again to use them.",
  );
  expect(hero().getByRole("button", { name: "Review" })).toBeTruthy();
  cleanup();
  // No seed, nothing to have changed since.
  showRun(run("new"), { draft: { settings: { x: true } } });
  expect(note()).toBeNull();
});

test("the first Play with changes pending asks once: Play anyway launches", async () => {
  const launch = vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "ok", data: run("started").run });
  showRun(run("ready", {}, summary({ id: 4, settings: {} })), {
    draft: { settings: { x: true } },
  });
  fireEvent.click(hero().getByRole("button", { name: "Play" }));
  const dialog = await screen.findByRole("dialog", { name: "Play this seed?" });
  expect(
    within(dialog).getByText(
      "1 change won't be in it, and settings lock once you start",
    ),
  ).toBeTruthy();
  expect(launch).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Play anyway" }));
  await waitFor(() => expect(launch).toHaveBeenCalledOnce());
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Play anyway on a stale target asks about the rebuild next, and launches nothing yet", async () => {
  const launch = vi.spyOn(commands, "runLaunch");
  showRun(run("ready", {}, summary({ id: 4, settings: {} })), {
    draft: { settings: { x: true } },
  });
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [
        {
          name: TARGET.name,
          app: true,
          mod_dir: true,
          running: false,
          build: { status: { kind: "stale" }, text: null, command: true },
        },
      ],
    }),
  );
  fireEvent.click(hero().getByRole("button", { name: "Play" }));
  const dialog = await screen.findByRole("dialog", { name: "Play this seed?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Play anyway" }));
  expect(await screen.findByText(`Rebuild ${TARGET.name} first?`)).toBeTruthy();
  expect(screen.queryByRole("dialog", { name: "Play this seed?" })).toBeNull();
  expect(launch).not.toHaveBeenCalled();
});

test("Generate again first, from the question, generates instead of playing", async () => {
  const launch = vi.spyOn(commands, "runLaunch");
  const generate = vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  showRun(run("ready", {}, summary({ id: 4, settings: {} })), {
    draft: { settings: { x: true } },
  });
  fireEvent.click(hero().getByRole("button", { name: "Play" }));
  const dialog = await screen.findByRole("dialog", { name: "Play this seed?" });
  fireEvent.click(
    within(dialog).getByRole("button", { name: "Generate again first" }),
  );
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
  expect(launch).not.toHaveBeenCalled();
});

test("a ready run with nothing changed plays at once", async () => {
  const launch = vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "ok", data: run("started").run });
  showRun(run("ready", {}, summary({ id: 4, settings: {} })));
  fireEvent.click(hero().getByRole("button", { name: "Play" }));
  await waitFor(() => expect(launch).toHaveBeenCalledOnce());
  expect(screen.queryByRole("dialog")).toBeNull();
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

test("the card names the description, the target once, and the kind", () => {
  showRun(run("ready", { note: "Tuesday run" }));
  expect(hero().getByText("Tuesday run")).toBeTruthy();
  expect(hero().getByText("Emu")).toBeTruthy();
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
    note: "",
    known: `${issue.title}\n${issue.body}`,
    kind: "seed",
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

test("the menu offers favorites, a new playthrough, the target, the save folder, Reinstall with this app, then Change seed, Restore a save and Delete", async () => {
  showRun(run("ready"));
  fireEvent.keyDown(button("FakeRun menu"), { key: "Enter" });
  const items = (await screen.findAllByRole("menuitem")).map(
    (i) => i.textContent,
  );
  expect(items).toEqual([
    "Save settings as favorite…",
    "New playthrough with these…",
    "Change target…",
    "Open save folder",
    "Reinstall with this app",
    "Change seed…",
    "Restore a save…",
    "Delete…",
  ]);
});

test("a started run's menu has no Change target, and a new run's no Change seed", async () => {
  showRun(run("started"));
  fireEvent.keyDown(button("FakeRun menu"), { key: "Enter" });
  const started = (await screen.findAllByRole("menuitem")).map(
    (i) => i.textContent,
  );
  expect(started).not.toContain("Change target…");
  expect(started).toContain("Change seed…");
  cleanup();
  showRun(run("new"));
  fireEvent.keyDown(button("FakeRun menu"), { key: "Enter" });
  const fresh = (await screen.findAllByRole("menuitem")).map(
    (i) => i.textContent,
  );
  expect(fresh).not.toContain("Change seed…");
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
  await menu("Change target…");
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

test("Delete asks once, deletes the run with its save, and leaves it", async () => {
  const del = vi
    .spyOn(commands, "runDelete")
    .mockResolvedValue({ status: "ok", data: null });
  showRun(run("ready"));
  await menu("Delete…");
  const dialog = await screen.findByRole("dialog", {
    name: "Delete Playthrough",
  });
  expect(within(dialog).getByText("Delete FakeRun and its save?")).toBeTruthy();
  fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(del).toHaveBeenCalledWith("fake-run"));
  await waitFor(() => expect(useRoute.getState().run).toBeNull());
});

test("the hero has a Share button beside the menu, leading with the share string", () => {
  showRun(run("ready"));
  expect(hero().getByRole("button", { name: "Share string" })).toBeTruthy();
  expect(
    hero().getByRole("button", { name: "More ways to share" }),
  ).toBeTruthy();
});
