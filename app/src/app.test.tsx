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
import { App } from "@/app";
import { type Config, commands, type RunRow, type Summary } from "@/bindings";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { Sidebar } from "@/shell/sidebar";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { fullDraft, useRunDrafts } from "@/stores/draft";
import { useLive } from "@/stores/live";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { useSetup } from "@/stores/setup";
import { useUi } from "@/stores/ui";
import { runRow, summary, toggleDef } from "@/test/fixtures";

const toggle = (id: string, group: string) => toggleDef(id, { group });

const seed = summary({
  id: 7,
  chests: 104,
  changed: 92,
  icons: ["Sun", "Moon", "Sun", "Key", "Fish"],
});

/** The config each test starts from. */
const CONFIG: Config = {
  game: "/oot.nup",
  targets: [{ name: "Emu", app: "/a.app", mod_dir: "/m" }],
};

const backend = {
  config: CONFIG,
  installed: null as Summary | null,
  running: false,
  runs: [] as RunRow[],
};

// Wrapping the commands would hide the spies below.
vi.mock("@/lib/timing", () => ({ timeCommands: () => {} }));

vi.mock("@/bindings", () => ({
  events: {
    appLog: { listen: () => Promise.resolve(() => {}) },
    liveEvent: { listen: () => Promise.resolve(() => {}) },
    checksEvent: { listen: () => Promise.resolve(() => {}) },
    knownEvent: { listen: () => Promise.resolve(() => {}) },
    markEvent: { listen: () => Promise.resolve(() => {}) },
    doorsEvent: { listen: () => Promise.resolve(() => {}) },
    standingEvent: { listen: () => Promise.resolve(() => {}) },
    roomHintsEvent: { listen: () => Promise.resolve(() => {}) },
    hintReadEvent: { listen: () => Promise.resolve(() => {}) },
    itemsEvent: { listen: () => Promise.resolve(() => {}) },
    runsChanged: { listen: () => Promise.resolve(() => {}) },
    quickReport: { listen: () => Promise.resolve(() => {}) },
  },
  commands: {
    schema: () =>
      Promise.resolve([toggle("a", "General"), toggle("b", "Cutscenes")]),
    config: () => Promise.resolve({ status: "ok", data: backend.config }),
    status: () =>
      Promise.resolve({
        status: "ok",
        data: {
          game: true,
          targets: [
            { name: "Emu", app: true, mod_dir: true, running: backend.running },
          ],
        },
      }),
    history: () =>
      Promise.resolve({
        status: "ok",
        data: {
          installed: backend.installed,
          entries: backend.installed ? [backend.installed] : [],
        },
      }),
    spoiler: vi.fn(() =>
      Promise.resolve({
        status: "ok",
        data: {
          spots: [],
          events: [],
          unprovable: [],
          entrances: [],
          dogs: [],
        },
      }),
    ),
    runDraft: vi.fn(() => Promise.resolve({ status: "ok", data: {} })),
    seedPreview: () =>
      Promise.resolve({
        status: "ok",
        data: { checks: 12, shuffled: 10, real: 4 },
      }),
    runs: () => Promise.resolve({ status: "ok", data: backend.runs }),
    runProgress: () => Promise.resolve({ status: "ok", data: null }),
    timeline: () =>
      Promise.resolve({ status: "ok", data: { untimed: [], moments: [] } }),
    appLogState: () =>
      Promise.resolve({ lines: [], file: null, unsaved: null }),
    liveFollow: vi.fn(),
    liveState: () =>
      Promise.resolve({
        status: { state: "Waiting", reason: null },
        events: [],
        dropped: 0,
        next: 0,
      }),
    checksState: () =>
      Promise.resolve({
        status: "ok",
        data: { id: null, rows: [], doors: [] },
      }),
    itemsState: () =>
      Promise.resolve({
        status: "ok",
        data: { cells: [], goals: [], dogs: [], options: { sections: [] } },
      }),
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
    devPopOut: vi.fn(() => Promise.resolve({ status: "ok", data: null })),
  },
}));

beforeEach(() => {
  // Most tests are of a set up app, with the stepper behind it.
  useUi.setPath("welcome.done", true);
});

afterEach(() => {
  cleanup();
  useSetup.setState({ open: undefined, step: 0, firstRun: null });
  backend.config = CONFIG;
  backend.installed = null;
  backend.running = false;
  backend.runs = [];
  useRoute.setState(ROUTE);
  useUi.setPath("welcome.done", false);
});

const TARGET = { name: "Emu" };

/** A run on the target the tests use, with its seed when it has one. */
const run = (state: RunRow["state"], over: Partial<RunRow["run"]> = {}) =>
  runRow(
    {
      target: TARGET.name,
      seed: state === "new" ? null : String(seed.id),
      ...over,
    },
    { state, seed: state === "new" ? null : seed },
  );

/** Opens `row` in the stores, as the app does with the saved route. */
function open(row: RunRow, tab: "Play" | "Checks" | "Spoiler" = "Play") {
  backend.runs = [row];
  useRuns.setState({ rows: [row], loaded: true });
  useRoute.setState({ ...ROUTE, tab, run: row.run.id });
}

/** The sidebar over stores holding two groups, the first drifted. A run is
 * open in it when `row` is given. */
function sidebar(row?: RunRow) {
  if (row) open(row);
  // The first group's setting is on, where the run's seed had it off.
  useConfig.setPath("schema", [
    toggle("fake-speed", "General"),
    toggle("fake-cutscene", "Cutscenes"),
  ]);
  useConfig.setPath("groups", [{ name: "General" }, { name: "Cutscenes" }]);
  useSeeds.setPath("status", { game: true, targets: [] });
  if (row) {
    useRunDrafts.setState({
      drafts: {
        [row.run.id]: fullDraft({ settings: { "fake-speed": true } }),
      },
    });
  }
  render(
    <ScopeContext.Provider value={scopeOf(row?.run.id ?? null)}>
      <Sidebar />
    </ScopeContext.Provider>,
  );
}

/** The sidebar, whose items share names with the Play page's tiles. */
const nav = () => within(screen.getByRole("complementary"));

const item = (name: RegExp) => nav().getByRole("button", { name });

test("the Live item carries a dot while recording or waiting", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  useLive.setPath("status.state", "Waiting");
  sidebar(run("started"));
  expect(screen.getByLabelText("waiting")).toBeTruthy();
  act(() => useLive.setPath("status.state", "Recording"));
  const live = item(/^Live/);
  expect(live.contains(screen.getByLabelText("recording"))).toBe(true);
  fireEvent.click(live);
  expect(useRoute.getState().tab).toBe("Live");
});

/** The sidebar's buttons in order, then its group titles. */
const labels = () =>
  within(screen.getByRole("navigation", { name: "Sidebar" }))
    .getAllByRole("button")
    .map((b) => b.textContent);
const titles = () =>
  [
    ...screen
      .getByRole("navigation", { name: "Sidebar" })
      .querySelectorAll(".type-overline"),
  ].map((p) => p.textContent);

const GROUPS = ["General", "Cutscenes"];
const COSMETICS = ["Colors", "Audio"];
const TRACKER = ["Checks", "Map", "Items", "Timeline", "Live", "Spoiler Log"];

/** The sidebar's items in order, its hairlines marked, then the group
 * titles. Reads the nav and nothing of the foot. */
const order = () =>
  [
    ...screen
      .getByRole("navigation", { name: "Sidebar" })
      .querySelectorAll("button, hr, .type-overline"),
  ].map((el) => (el.tagName === "HR" ? "---" : el.textContent));

test("outside a run the sidebar has the Playthroughs page, one Defaults group and the app", () => {
  sidebar();
  expect(labels()).toEqual([
    "Playthroughs",
    ...GROUPS,
    "Plando",
    "Locations",
    "Mods",
    ...COSMETICS,
    "Settings",
    "Targets",
    "Logs",
  ]);
  expect(titles()).toEqual(["Defaults", "App"]);
  expect(item(/^Playthroughs/).getAttribute("aria-current")).toBe("page");
});

test("Defaults' hairline sits between the randomizer pages and Colors", () => {
  sidebar();
  const all = order();
  expect(all.slice(all.indexOf("Mods"), all.indexOf("Audio") + 1)).toEqual([
    "Mods",
    "---",
    "Colors",
    "Audio",
  ]);
});

test("a ready run lists its tracker and its settings, with the run as the way to Play", () => {
  sidebar(run("ready", { name: "Ganon's Gauntlet" }));
  expect(labels()).toEqual([
    "Playthroughs",
    "Ganon's GauntletReady to play · Emu 1.1.1",
    ...TRACKER,
    ...GROUPS,
    "Plando",
    "Locations",
    "Mods",
    ...COSMETICS,
    "Logs",
  ]);
  expect(titles()).toEqual(["Tracker", "Settings", "Cosmetics"]);
  // The way back is first, and the run's item has no separate Play beside it.
  expect(nav().queryByRole("button", { name: /^Play$/ })).toBeNull();
  expect(labels().at(-1)).toBe("Logs");
});

test("the run's item is current on Play, and only there", () => {
  sidebar(run("ready", { name: "Ganon's Gauntlet" }));
  const runItem = item(/^Ganon's Gauntlet/);
  expect(runItem.getAttribute("aria-current")).toBe("page");
  act(() =>
    useRoute.setState({
      ...ROUTE,
      tab: "Settings",
      section: "General",
      run: "fake-run",
    }),
  );
  expect(runItem.getAttribute("aria-current")).toBeNull();
  fireEvent.click(runItem);
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "fake-run" });
  expect(runItem.getAttribute("aria-current")).toBe("page");
});

test("a run with no seed says Not generated yet, with no version", () => {
  sidebar(run("new"));
  expect(screen.getByText("Not generated yet · Emu")).toBeTruthy();
});

test("the target is said once: a name that carries the version stands alone", () => {
  const row = run("ready", { target: "Native 1.1.1" });
  sidebar(row);
  expect(screen.getByText("Ready to play · Native 1.1.1")).toBeTruthy();
});

test("an AP run not started drops the groups and Plando, and keeps Mods", () => {
  sidebar(
    run("new", { name: "Slot run", kind: { type: "ap", file: "/a.apznx" } }),
  );
  expect(labels().slice(1)).toEqual([
    "Slot runNot generated yet · Emu",
    "Mods",
    ...COSMETICS,
    "Logs",
  ]);
  expect(titles()).toEqual(["Settings", "Cosmetics"]);
});

test("a run started has the Save Editor, the Tracker and Cosmetics, Logs last", () => {
  const played = Math.floor(Date.now() / 1000) - 2 * 3600;
  sidebar(
    run("started", { started: played, played, name: "Ganon's Gauntlet" }),
  );
  expect(labels()).toEqual([
    "Playthroughs",
    "Ganon's GauntletIn progress · played 2h ago",
    "Save Editor",
    "Checks",
    "Map",
    "Items",
    "Timeline",
    "Live",
    "Spoiler Log",
    ...COSMETICS,
    "Logs",
  ]);
  expect(titles()).toEqual(["Tracker", "Cosmetics"]);
});

test("the header's way back opens the Playthroughs page", () => {
  sidebar(run("ready"));
  fireEvent.click(item(/^Playthroughs/));
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: null });
});

test("the live watch follows the run the window opens", async () => {
  vi.mocked(commands.liveFollow).mockClear();
  open(run("started"));
  render(<App />);
  await screen.findByRole("navigation", { name: "Sidebar" });
  expect(commands.liveFollow).toHaveBeenLastCalledWith("fake-run");
  act(() => useRoute.setPath("run", null));
  expect(commands.liveFollow).toHaveBeenLastCalledWith(null);
});

test("the header shows a dot while the run's game plays its seed", () => {
  sidebar(run("started"));
  expect(screen.queryByLabelText("playing")).toBeNull();
  const target = { name: "Emu", app: true, mod_dir: true, running: true };
  // The game runs, but its mod holds another run's seed.
  act(() =>
    useSeeds.setPath("status.targets", [{ ...target, run: "other-run" }]),
  );
  expect(screen.queryByLabelText("playing")).toBeNull();
  act(() =>
    useSeeds.setPath("status.targets", [{ ...target, run: "fake-run" }]),
  );
  expect(screen.getByLabelText("playing")).toBeTruthy();
});

test("the Spoiler Log item opens the Spoiler tab", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  sidebar(run("started"));
  fireEvent.click(item(/^Spoiler Log/));
  expect(useRoute.getState().tab).toBe("Spoiler");
  expect(item(/^Spoiler Log/).getAttribute("aria-current")).toBe("page");
});

test("the Spoiler tab shows the installed seed's spoiler inline once revealed", async () => {
  backend.installed = seed;
  open(run("started"));
  render(<App />);
  const list = await screen.findByRole("navigation", { name: "Sidebar" });
  fireEvent.click(within(list).getByRole("button", { name: /^Spoiler Log/ }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Reveal Spoiler Log" }),
  );
  expect(await screen.findByText(/only its checks show/)).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(commands.spoiler).toHaveBeenCalledWith(7);
});

test("while the game runs, the Spoiler tab stays covered until revealed", async () => {
  vi.mocked(commands.spoiler).mockClear();
  backend.installed = seed;
  backend.running = true;
  open(run("started"), "Spoiler");
  render(<App />);
  const reveal = await screen.findByRole("button", {
    name: "Reveal Spoiler Log",
  });
  expect(commands.spoiler).not.toHaveBeenCalled();
  fireEvent.click(reveal);
  expect(await screen.findByText(/only its checks show/)).toBeTruthy();
  // It stays revealed for this seed when the tab opens again.
  act(() => useRoute.setPath("tab", "Checks"));
  act(() => useRoute.setPath("tab", "Spoiler"));
  expect(
    screen.queryByRole("button", { name: "Reveal Spoiler Log" }),
  ).toBeNull();
});

test("the Spoiler tab of a run with no seed says where to make it", async () => {
  open(run("new"), "Spoiler");
  render(<App />);
  expect(
    await screen.findByText("Generate this run's seed on Play first."),
  ).toBeTruthy();
});

test("each schema group is an item, marked when it holds changes", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  sidebar(run("ready"));
  const list = screen.getByRole("navigation", { name: "Sidebar" });
  expect(within(item(/^General/)).getByLabelText("changed")).toBeTruthy();
  expect(within(item(/^Cutscenes/)).queryByLabelText("changed")).toBeNull();
  fireEvent.click(within(list).getByRole("button", { name: /^Cutscenes/ }));
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "Cutscenes",
  });
});

test("the defaults mark a group changed from the base game", () => {
  sidebar();
  // Nothing differs from the base game yet.
  expect(within(item(/^General/)).queryByLabelText("changed")).toBeNull();
  act(() => useConfig.setPath("config.settings", { "fake-speed": true }));
  expect(within(item(/^General/)).getByLabelText("changed")).toBeTruthy();
  expect(within(item(/^Cutscenes/)).queryByLabelText("changed")).toBeNull();
});

test("a run with no seed marks nothing, whatever it changed from the base game", () => {
  sidebar(run("new"));
  expect(within(item(/^General/)).queryByLabelText("changed")).toBeNull();
});

test("the Checks item counts the seed's checks done", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  useChecks.setState((c) => ({ ...c, id: 7, done: 41, total: 112 }));
  sidebar(run("started"));
  expect(within(item(/^Checks/)).getByText("41/112")).toBeTruthy();
});

test("without developer tools the sidebar has no dev panel", () => {
  useConfig.setPath("config.dev_tools", false);
  sidebar();
  expect(nav().queryByRole("button", { name: /^Dev panel/ })).toBeNull();
});

test("the dev panel button shows with developer tools and opens the panel", () => {
  sidebar();
  expect(screen.queryByRole("button", { name: /^Dev panel/ })).toBeNull();
  act(() => useConfig.setPath("config.dev_tools", true));
  fireEvent.click(item(/^Dev panel/));
  expect(commands.devPopOut).toHaveBeenCalled();
});

test("the current page is marked", () => {
  useRoute.setPath("tab", "Settings");
  useRoute.setPath("section", "Cutscenes");
  sidebar();
  expect(item(/^Cutscenes/).getAttribute("aria-current")).toBe("page");
  expect(item(/^Playthroughs/).getAttribute("aria-current")).toBeNull();
});

test("clicking a group in the app opens its page", async () => {
  render(<App />);
  await screen.findByRole("complementary");
  fireEvent.click(await nav().findByRole("button", { name: /^Cutscenes/ }));
  expect(
    await screen.findByRole("heading", { level: 1, name: "Cutscenes" }),
  ).toBeTruthy();
  expect(item(/^Cutscenes/).getAttribute("aria-current")).toBe("page");
});

const WELCOME = { level: 1, name: "Welcome to zootr-nx" } as const;

test("a first launch shows the stepper, and Skip lands on Playthroughs for good", async () => {
  backend.config = {};
  useUi.setPath("welcome.done", false);
  render(<App />);
  expect(await screen.findByRole("heading", WELCOME)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Skip" }));
  expect(
    await screen.findByRole("heading", {
      level: 1,
      name: "Start your first playthrough",
    }),
  ).toBeTruthy();
  expect(screen.queryByRole("heading", WELCOME)).toBeNull();
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: null });
  // The next launch: the Playthroughs page says what's missing.
  cleanup();
  useSetup.setState({ open: undefined });
  render(<App />);
  expect(
    await screen.findByRole("heading", {
      level: 1,
      name: "Start your first playthrough",
    }),
  ).toBeTruthy();
  expect(screen.queryByRole("heading", WELCOME)).toBeNull();
  expect(screen.getByText(/No game dump yet/)).toBeTruthy();
});

test("Finish Setting Up brings the stepper back on the step that's missing", async () => {
  backend.config = { game: "/oot.nup" };
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Finish Setting Up" }),
  );
  expect(await screen.findByRole("heading", WELCOME)).toBeTruthy();
  expect(
    screen
      .getByRole("listitem", { current: "step" })
      .textContent?.includes("Where You Play"),
  ).toBe(true);
});

test("a dump, a target and a run never see the stepper", async () => {
  backend.runs = [run("ready", { name: "Ganon's Gauntlet" })];
  useUi.setPath("welcome.done", false);
  render(<App />);
  expect(
    await screen.findByRole("heading", { level: 1, name: "Playthroughs" }),
  ).toBeTruthy();
  expect(screen.queryByRole("heading", WELCOME)).toBeNull();
});

test("Play inside a run is its card, then its Settings section", async () => {
  open(run("new", { name: "Ganon's Gauntlet" }));
  render(<App />);
  expect(
    await screen.findByRole("heading", { level: 2, name: "Ganon's Gauntlet" }),
  ).toBeTruthy();
  expect(screen.getByRole("region", { name: "Settings" })).toBeTruthy();
  expect(screen.queryByRole("tab", { name: /^Build/ })).toBeNull();
  expect(screen.queryByText("Get Started")).toBeNull();
});

test("the app opens on the Playthroughs page, and a card enters the run in its scope", async () => {
  backend.runs = [run("ready", { name: "Ganon's Gauntlet" })];
  render(<App />);
  fireEvent.click(
    await screen.findByRole("heading", { name: "Ganon's Gauntlet" }),
  );
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "fake-run" });
  // The run's header, and its pages reading the run's draft.
  expect(
    await nav().findByRole("button", { name: /^Playthroughs/ }),
  ).toBeTruthy();
  expect(screen.getAllByText("Ganon's Gauntlet").length).toBeGreaterThan(0);
  await waitFor(() =>
    expect(commands.runDraft).toHaveBeenCalledWith("fake-run"),
  );
  // The way back leaves it.
  fireEvent.click(nav().getByRole("button", { name: /^Playthroughs/ }));
  expect(useRoute.getState().run).toBeNull();
  expect(
    await screen.findByRole("heading", { level: 1, name: "Playthroughs" }),
  ).toBeTruthy();
});

test("a run deleted since the route was saved falls back to Playthroughs", async () => {
  useRoute.setState({ ...ROUTE, tab: "Map", run: "gone" });
  render(<App />);
  expect(
    await screen.findByRole("heading", {
      level: 1,
      name: "Start your first playthrough",
    }),
  ).toBeTruthy();
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: null });
});

test("a started run refuses the Randomizer pages: a saved route to one lands on Play", async () => {
  backend.runs = [run("started")];
  useRoute.setState({
    ...ROUTE,
    tab: "Settings",
    section: "General",
    run: "fake-run",
  });
  render(<App />);
  await waitFor(() =>
    expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "fake-run" }),
  );
  expect(nav().queryByRole("button", { name: /^General/ })).toBeNull();
});

test("the breadcrumb names the run, or Defaults outside one", async () => {
  backend.runs = [run("started", { name: "Ganon's Gauntlet" })];
  open(run("started", { name: "Ganon's Gauntlet" }), "Checks");
  render(<App />);
  const bar = async () => {
    await screen.findByRole("button", { name: "Search" });
    return screen.getByRole("list", { name: "Breadcrumb" }).textContent;
  };
  expect(await bar()).toBe("PlaythroughsGanon's GauntletChecks");
  act(() =>
    useRoute.setState({ ...ROUTE, tab: "Settings", section: "General" }),
  );
  expect(await bar()).toBe("DefaultsGeneral");
});
