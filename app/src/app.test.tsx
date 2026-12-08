import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "@/app";
import { type Config, commands, type RunRow, type Summary } from "@/bindings";
import { Sidebar } from "@/shell/sidebar";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useLive } from "@/stores/live";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { openSpoiler, useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { summary, toggleDef } from "@/test/fixtures";

const toggle = (id: string, group: string) => toggleDef(id, { group });

const seed = summary({
  id: 7,
  chests: 104,
  changed: 92,
  icons: ["Sun", "Moon", "Sun", "Key", "Fish"],
});

/** The config each test starts from. */
const CONFIG: Config = {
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
    doorsEvent: { listen: () => Promise.resolve(() => {}) },
    standingEvent: { listen: () => Promise.resolve(() => {}) },
    roomHintsEvent: { listen: () => Promise.resolve(() => {}) },
    stoneReadEvent: { listen: () => Promise.resolve(() => {}) },
    itemsEvent: { listen: () => Promise.resolve(() => {}) },
    runsChanged: { listen: () => Promise.resolve(() => {}) },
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
        },
      }),
    ),
    runs: () => Promise.resolve({ status: "ok", data: backend.runs }),
    appLogState: () =>
      Promise.resolve({ lines: [], file: null, unsaved: null }),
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
        data: { cells: [], options: { sections: [] } },
      }),
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
    devPopOut: vi.fn(() => Promise.resolve({ status: "ok", data: null })),
  },
}));

afterEach(() => {
  cleanup();
  backend.config = CONFIG;
  backend.installed = null;
  backend.running = false;
  backend.runs = [];
  useRoute.setState(ROUTE);
  useUi.setPath("welcome.done", false);
  useUi.setPath("getStarted.dismissed", false);
});

/** The sidebar over stores holding two groups, the first drifted. */
function sidebar() {
  useConfig.setPath("groups", [{ name: "General" }, { name: "Cutscenes" }]);
  useSeeds.setPath("status", { game: true, targets: [] });
  useSeeds.setPath("drift", [
    {
      def: toggle("fake-speed", "General"),
      before: "off",
      after: "on",
    },
  ]);
  render(<Sidebar />);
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
  sidebar();
  expect(screen.getByLabelText("waiting")).toBeTruthy();
  act(() => useLive.setPath("status.state", "Recording"));
  const live = item(/^Live/);
  expect(live.contains(screen.getByLabelText("recording"))).toBe(true);
  fireEvent.click(live);
  expect(useRoute.getState().tab).toBe("Live");
});

/** The run group's buttons, found by its heading. */
const runItems = (heading: string) =>
  within(screen.getByText(heading).parentElement as HTMLElement)
    .getAllByRole("button")
    .map((b) => b.textContent);

test("Play sits alone above the run group, which holds the seed's views", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  sidebar();
  const list = screen.getByRole("navigation");
  expect(list.querySelector("button")?.textContent).toBe("Play");
  expect(runItems("Installed Seed")).toEqual([
    "Checks",
    "Map",
    "Items",
    "Timeline",
    "Live",
    "Spoiler Log",
  ]);
});

test("the run group is the current run whether or not the game runs", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  sidebar();
  expect(runItems("Installed Seed")).toHaveLength(6);
  act(() => useSeeds.setPath("running", true));
  expect(runItems("Installed Seed")).toHaveLength(6);
});

test("the run group is hidden with no seed installed", () => {
  sidebar();
  expect(screen.queryByText("Installed Seed")).toBeNull();
  for (const name of [
    /^Checks/,
    /^Map/,
    /^Items/,
    /^Timeline/,
    /^Live/,
    /^Spoiler Log/,
  ])
    expect(screen.queryByRole("button", { name })).toBeNull();
  act(() =>
    useSeeds.setPath("history", {
      installed: seed,
      entries: [seed],
      ap_refresh: false,
    }),
  );
  expect(runItems("Installed Seed")).toHaveLength(6);
});

test("the Timeline item opens the installed seed's, not the one History opened", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  useShell.setPath("timeline", 3);
  sidebar();
  fireEvent.click(item(/^Timeline/));
  expect(useRoute.getState().tab).toBe("Timeline");
  expect(useShell.getState().timeline).toBeUndefined();
});

test("the Spoiler Log item opens the Spoiler tab", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  sidebar();
  fireEvent.click(item(/^Spoiler Log/));
  expect(useRoute.getState().tab).toBe("Spoiler");
  expect(item(/^Spoiler Log/).getAttribute("aria-current")).toBe("page");
  expect(useShell.getState().spoiler).toBeUndefined();
});

test("the Spoiler tab shows the installed seed's spoiler inline once revealed", async () => {
  backend.installed = seed;
  render(<App />);
  const list = await screen.findByRole("navigation");
  fireEvent.click(within(list).getByRole("button", { name: /^Spoiler Log/ }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Reveal Spoiler Log" }),
  );
  expect(await screen.findByText(/only its checks show/)).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(commands.spoiler).toHaveBeenCalledWith(7);
});

test("History's spoiler of the installed seed is covered too", async () => {
  vi.mocked(commands.spoiler).mockClear();
  backend.installed = seed;
  render(<App />);
  await screen.findByRole("navigation");
  act(() => openSpoiler(seed));
  const dialog = await screen.findByRole("dialog");
  expect(
    within(dialog).getByRole("button", { name: "Reveal Spoiler Log" }),
  ).toBeTruthy();
  expect(commands.spoiler).not.toHaveBeenCalled();
});

test("while the game runs, the Spoiler tab stays covered until revealed", async () => {
  vi.mocked(commands.spoiler).mockClear();
  backend.installed = seed;
  backend.running = true;
  useRoute.setPath("tab", "Spoiler");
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

test("the Spoiler tab says so with no seed installed", async () => {
  useRoute.setPath("tab", "Spoiler");
  render(<App />);
  expect(await screen.findByText("No seed is installed")).toBeTruthy();
});

test("each schema group is an item, marked when it holds changes", () => {
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  useChecks.setState((c) => ({ ...c, id: 7, done: 41, total: 112 }));
  useConfig.setPath("config.dev_tools", true);
  useConfig.setPath("config.test.spawn", "Map/Spot");
  sidebar();
  const list = screen.getByRole("navigation");
  expect(within(item(/^Checks/)).getByText("41/112")).toBeTruthy();
  expect(within(item(/^General/)).getByLabelText("changed")).toBeTruthy();
  expect(within(item(/^Cutscenes/)).queryByLabelText("changed")).toBeNull();
  expect(within(item(/^Test Setup/)).getByText("On")).toBeTruthy();
  fireEvent.click(within(list).getByRole("button", { name: /^Cutscenes/ }));
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "Cutscenes",
  });
});

test("without developer tools the sidebar has no Test setup or dev panel", () => {
  useConfig.setPath("config.dev_tools", false);
  sidebar();
  expect(nav().queryByRole("button", { name: /^Test Setup/ })).toBeNull();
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
  expect(item(/^Play/).getAttribute("aria-current")).toBeNull();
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

test("a first launch shows the welcome, and Skip lands on Play for good", async () => {
  backend.config = {};
  render(<App />);
  const welcome = { level: 1, name: "Welcome to zootr-nx" } as const;
  expect(await screen.findByRole("heading", welcome)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Skip" }));
  expect(screen.queryByRole("heading", welcome)).toBeNull();
  expect(useRoute.getState().tab).toBe("Play");
  cleanup();
  render(<App />);
  expect(await screen.findByText("Get Started")).toBeTruthy();
  expect(screen.queryByRole("heading", welcome)).toBeNull();
});

test("Play shows Get started with no seed installed, ticking what's done", async () => {
  render(<App />);
  expect(await screen.findByText("Get Started")).toBeTruthy();
  // The mock's status has a dump, and the config a target.
  expect(screen.getAllByLabelText("done")).toHaveLength(2);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByText("Get Started")).toBeNull();
});

test("Get started stays gone once a seed was made, even uninstalled", async () => {
  render(<App />);
  await screen.findByText("Get Started");
  act(() =>
    useSeeds.setPath("history", {
      installed: null,
      entries: [seed],
      ap_refresh: false,
    }),
  );
  expect(screen.queryByText("Get Started")).toBeNull();
});
