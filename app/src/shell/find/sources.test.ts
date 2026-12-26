import { afterEach, expect, test, vi } from "vitest";
import type { Row, SettingDef } from "@/bindings";
import { APP_FIELDS, MOD_FIELDS } from "@/lib/app-fields";
import { GROUP_HELP, TOPICS } from "@/lib/help-topics";
import type { Mode } from "@/lib/nav";
import {
  type ActionState,
  actions,
  checks,
  type Hit,
  pages,
  recents,
  search,
  settings,
} from "@/shell/find/sources";
import { useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";
import { runRow, toggleDef } from "@/test/fixtures";

vi.mock("@/lib/reveal", async (real) => ({
  ...(await real<typeof import("@/lib/reveal")>()),
  reveal: vi.fn(),
}));

// Restored even when an assertion fails, so fake timers never leak on.
afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

const def = (over: Partial<SettingDef> = {}) =>
  toggleDef("fake-cows", {
    group: "Shuffles",
    label: "Shuffle fake cows",
    description: "Untested. Each fake cow gives an item.",
    section_about: "",
    ...over,
  });

const row = (hash: string, label: string | null = null): Row => ({
  spot: {
    hash,
    area: "FakeArea",
    area_name: "Fake Forest",
    holder: "",
    vanilla: "FakeChest",
    item: "",
    place: `Fake Place ${hash}`,
  },
  checked: false,
  known: false,
  tracked: false,
  flag: null,
  label,
  mark: null,
  status: "unknown",
  age: null,
  first: null,
  by: null,
  ticked: null,
  hint: null,
  got: null,
  unshuffled: false,
});

const STATE: ActionState = {
  run: runRow({ target: "Emu" }, { state: "ready" }),
  blocked: "",
  generating: false,
  busy: false,
  cantPlay: "",
  stale: false,
  theme: "system",
  generate: vi.fn(),
  stop: vi.fn(),
  play: vi.fn(() => Promise.resolve(undefined)),
  nextTheme: vi.fn(),
  checkNow: vi.fn(() => Promise.resolve("Up to date")),
  devTools: false,
  mapDev: false,
  toggleMapDev: vi.fn(),
};

const titled = (hits: Hit[], title: string) =>
  hits.find((h) => h.title === title);
const said = (id: keyof typeof TOPICS) => TOPICS[id].body.join(" ");

test("pages carry their trail, and the topics on them as their line", () => {
  const hits = pages(["Shuffles"], false, "outside");
  expect(titled(hits, "Targets")).toMatchObject({
    trail: ["App"],
    body: said("target"),
  });
  // Variables sits on Targets too: matched on, not shown.
  expect(titled(hits, "Targets")?.words).toContain(said("variables"));
  expect(titled(hits, "Shuffles")).toMatchObject({
    trail: ["Defaults"],
    body: GROUP_HELP.Shuffles?.body.join(" "),
  });
  const run = pages(["Shuffles"], false, "started");
  expect(titled(run, "Favorites")).toBeUndefined();
  expect(titled(run, "History")).toBeUndefined();
  expect(titled(run, "Colors")?.trail).toEqual(["Cosmetics"]);
  expect(titled(run, "Save Editor")?.trail).toEqual([]);
});

test("pages are those of the sidebar for the run's state", () => {
  const titles = (mode: Mode, devTools = false) =>
    pages(["Shuffles"], devTools, mode).map((h) => h.title);
  expect(titles("outside")).toEqual([
    "Playthroughs",
    "Shuffles",
    "Plando",
    "Locations",
    "Mods",
    "Colors",
    "Audio",
    "Settings",
    "Targets",
    "Logs",
  ]);
  expect(titles("outside", true)).not.toContain("Test Setup");
  expect(titles("outside")).not.toContain("Dev map");
  expect(titles("outside", true)).toContain("Dev map");
  expect(titles("started", true)).not.toContain("Dev map");
  expect(
    pages(["Shuffles"], true, "outside").find((h) => h.title === "Dev map")
      ?.trail,
  ).toEqual(["Developer"]);
  expect(titles("unstarted")).toEqual(
    expect.arrayContaining(["Play", "Shuffles", "Plando", "Colors", "Logs"]),
  );
  for (const t of ["Save Editor", "Checks", "Settings", "Targets"])
    expect(titles("unstarted")).not.toContain(t);
  expect(titles("ready")).toEqual(
    expect.arrayContaining(["Play", "Checks", "Map", "Shuffles", "Colors"]),
  );
  expect(titles("ready")).not.toContain("Save Editor");
  expect(titles("ap-unstarted")).not.toContain("Shuffles");
  expect(titles("ap-unstarted")).not.toContain("Plando");
  expect(titles("ap-unstarted")).not.toContain("Locations");
  expect(titles("ap-unstarted")).toContain("Mods");
  expect(titles("unstarted")).toContain("Mods");
  expect(titles("started")).not.toContain("Mods");
  expect(titles("started")).toEqual(
    expect.arrayContaining([
      "Save Editor",
      "Checks",
      "Items",
      "Live",
      "Spoiler Log",
    ]),
  );
  expect(titles("started")).not.toContain("Shuffles");
  expect(titles("started")).toContain("Colors");
});

test("settings: the schema's by group, the app's and the targets' fields", () => {
  const hits = settings([def()], false, "outside");
  expect(titled(hits, "Shuffle fake cows")).toMatchObject({
    trail: ["Defaults", "Shuffles"],
    body: "Each fake cow gives an item.",
  });
  expect(titled(hits, "Mod Folder")).toMatchObject({
    trail: ["App", "Targets"],
    body: said("mod-folder"),
  });
  expect(titled(hits, MOD_FIELDS.randomizerTab.label)).toMatchObject({
    trail: ["Defaults", "Mods"],
    body: MOD_FIELDS.randomizerTab.description,
  });
  expect(titled(hits, APP_FIELDS.game.label)).toMatchObject({
    trail: ["App", "Settings"],
    body: said("game-dump"),
  });
  expect(titled(hits, APP_FIELDS.devTools.label)?.body).toBe(
    APP_FIELDS.devTools.description,
  );
  // A field only developers see.
  const dev = (on: boolean) =>
    settings([], on, "outside").some((h) => h.title.startsWith("Control File"));
  expect([dev(false), dev(true)]).toEqual([false, true]);
});

test("in a run, the settings are its draft's: none once started, and none of the app's", () => {
  const titles = (mode: Mode) =>
    settings([def()], false, mode).map((h) => h.title);
  expect(settings([def()], false, "unstarted")[0]?.trail).toEqual([
    "Settings",
    "Shuffles",
  ]);
  expect(titles("unstarted")).toEqual([
    "Shuffle fake cows",
    ...Object.values(MOD_FIELDS).map((f) => f.label),
  ]);
  expect(titles("ap-unstarted")).toEqual(
    Object.values(MOD_FIELDS).map((f) => f.label),
  );
  expect(titles("started")).toEqual([]);
});

test("opening a setting opens its page and its closed section", () => {
  // revealSetting calls the real reveal, which retries on a timer for its
  // control. Left running, a retry outlived the file's jsdom in CI.
  vi.useFakeTimers();
  useUi.setPath("settings.closed", ["Shuffles/Fake section", "Other/x"]);
  const [cows] = settings([def()], false, "outside");
  cows?.run();
  expect(useRoute.getPath("tab")).toBe("Settings");
  expect(useRoute.getPath("section")).toBe("Shuffles");
  expect(useUi.getPath("settings.closed")).toEqual(["Other/x"]);
});

test("a blocked Generate greys out and says why; Stop shows only while generating", () => {
  const hits = actions({
    ...STATE,
    run: runRow({}, { state: "new" }),
    blocked: "Choose your game dump first",
  });
  expect(titled(hits, "Generate")).toMatchObject({
    muted: true,
    body: "Choose your game dump first",
  });
  expect(titled(hits, "Stop Generating")).toBeUndefined();
  const busy = actions({ ...STATE, generating: true });
  expect(titled(busy, "Generate Again")?.body).toBe("A seed is generating");
  expect(titled(busy, "Stop Generating")).toBeTruthy();
});

test("a run's state picks its actions: Generate, Generate Again, Play", () => {
  const of = (state: "new" | "ready" | "started") =>
    actions({ ...STATE, run: runRow({}, { state }) }).map((h) => h.title);
  expect(of("new")).toContain("Generate");
  expect(of("new")).not.toContain("Play");
  expect(of("ready")).toEqual(
    expect.arrayContaining(["Generate Again", "Play"]),
  );
  expect(of("started")).toContain("Play");
  expect(of("started")).not.toContain("Generate Again");
  // Outside every run there is no seed to make or start.
  const outside = actions({ ...STATE, run: undefined }).map((h) => h.title);
  expect(outside).not.toContain("Play");
  expect(outside).not.toContain("Generate");
});

test("Play starts the run's target, and a stale game opens Play to ask", () => {
  const play = titled(actions(STATE), "Play");
  expect(play?.run()).toBeInstanceOf(Promise);
  const stale = titled(actions({ ...STATE, stale: true }), "Play");
  expect(stale?.run()).toBeUndefined();
  expect(useRoute.getPath("tab")).toBe("Play");
});

test("Map dev mode lists only with Developer Tools on, and opens the map turning on", () => {
  expect(titled(actions(STATE), "Map dev mode")).toBeUndefined();
  useRoute.setPath("tab", "Play");
  const off = titled(actions({ ...STATE, devTools: true }), "Map dev mode");
  off?.run();
  expect(STATE.toggleMapDev).toHaveBeenCalledTimes(1);
  expect(useRoute.getPath("tab")).toBe("Map");
  useRoute.setPath("tab", "Play");
  const on = actions({ ...STATE, devTools: true, mapDev: true });
  titled(on, "Map dev mode")?.run();
  expect(STATE.toggleMapDev).toHaveBeenCalledTimes(2);
  expect(useRoute.getPath("tab")).toBe("Play");
});

test("checks by place and label", () => {
  const [plain, labelled] = checks([row("a"), row("b", "fake skull")]);
  expect(plain).toMatchObject({
    trail: ["Checks", "Fake Forest"],
    title: "Fake Place a",
    body: undefined,
  });
  expect(labelled).toMatchObject({
    title: "Fake Place b",
    body: "your label: fake skull",
  });
});

test("opening a check the known filter hides shows it again", () => {
  useUi.setPath("checks.known", "only");
  checks([row("a")])[0]?.run();
  expect(useUi.getPath("checks.known")).toBe("all");
});

test("search wants every word in any order, title hits first", () => {
  const hits = settings([], true, "outside");
  expect(search(hits, "folder mod")[0]?.title).toBe("Mod Folder");
  expect(search(hits, "")).toEqual([]);
  // The label matches on its line, the other in its title, which wins.
  const byBody = search(
    checks([row("x", "fake moss"), row("fake moss")]),
    "moss",
  );
  expect(byBody.map((h) => h.title)).toEqual([
    "Fake Place fake moss",
    "Fake Place x",
  ]);
});

test("recents come back newest first, and a gone one drops, a Seeds one too", () => {
  const hits = checks([row("a"), row("b")]);
  const back = recents(hits, [
    { group: "checks", key: hits[1]?.found.key ?? "" },
    { group: "checks", key: "404" },
    { group: "seeds", key: "2" },
    { group: "checks", key: hits[0]?.found.key ?? "" },
  ]);
  expect(back.map((h) => [h.group, h.title])).toEqual([
    ["recent", "Fake Place b"],
    ["recent", "Fake Place a"],
  ]);
});
