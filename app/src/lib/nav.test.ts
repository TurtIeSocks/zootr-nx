import { expect, test } from "vitest";
import { crumbs, type Entry, ownPane, SIDEBAR, shows } from "@/lib/nav";

test("a page in a run starts with Playthroughs and the run's name", () => {
  expect(crumbs("Map", "x", "Ganon's Gauntlet")).toEqual([
    "Playthroughs",
    "Ganon's Gauntlet",
    "Map",
  ]);
  expect(crumbs("Play", "x", "Ganon's Gauntlet")).toEqual([
    "Playthroughs",
    "Ganon's Gauntlet",
    "Play",
  ]);
  expect(crumbs("Settings", "Shuffles", "Ganon's Gauntlet")).toEqual([
    "Playthroughs",
    "Ganon's Gauntlet",
    "Shuffles",
  ]);
  expect(crumbs("Settings", "colors", "Ganon's Gauntlet")).toEqual([
    "Playthroughs",
    "Ganon's Gauntlet",
    "Colors",
  ]);
});

test("outside a run the defaults' pages are Defaults, the app's App", () => {
  expect(crumbs("Play", "x")).toEqual(["Playthroughs"]);
  expect(crumbs("Settings", "Shuffles")).toEqual(["Defaults", "Shuffles"]);
  expect(crumbs("Settings", "plando")).toEqual(["Defaults", "Plando"]);
  expect(crumbs("Settings", "targets")).toEqual(["App", "Targets"]);
});

test("the pages that are gone have no place in the sidebar or Play", () => {
  expect(ownPane("test")).toBeUndefined();
  const sections = Object.values(SIDEBAR).flatMap((blocks) =>
    blocks.flatMap((b) =>
      b.entries.flatMap((e) =>
        typeof e === "object" && "section" in e ? [e.section] : [],
      ),
    ),
  );
  expect(sections).not.toContain("test");
});

test("an agent's run lists its tracker alone, under Agent runs and its name", () => {
  expect(SIDEBAR.boot.flatMap((b) => b.entries)).toEqual([
    { tab: "Checks" },
    { tab: "Map" },
    { tab: "Items" },
  ]);
  expect(crumbs("Map", "x", null, "fake kick")).toEqual([
    "Agent runs",
    "fake kick",
    "Map",
  ]);
  expect(crumbs("AgentRuns", "x")).toEqual(["Developer", "Agent runs"]);
  expect(SIDEBAR.outside.flatMap((b) => b.entries)).toContainEqual({
    tab: "AgentRuns",
    dev: true,
  });
});

test("the Dev map is a tab only while Developer Tools are on", () => {
  const dev: Entry = { tab: "DevMap", dev: true };
  expect(shows(dev, false)).toBe(false);
  expect(shows(dev, true)).toBe(true);
  expect(shows({ tab: "Map" }, false)).toBe(true);
  expect(shows({ section: "logs" }, false)).toBe(true);
  expect(shows("groups", false)).toBe(true);
  // It follows the Defaults, so whatever run is open leaves no mark on it.
  expect(crumbs("DevMap", "x")).toEqual(["Developer", "Dev map"]);
  expect(crumbs("DevMap", "x", "Ganon's Gauntlet")).toEqual([
    "Developer",
    "Dev map",
  ]);
  // Outside a run it sits in its own block after the Defaults, before App;
  // a run's tracker doesn't list it.
  const titles = SIDEBAR.outside.map((b) => b.title);
  expect(titles.indexOf("Developer")).toBe(titles.indexOf("Defaults") + 1);
  expect(titles.indexOf("App")).toBe(titles.indexOf("Developer") + 1);
  expect(SIDEBAR.outside.flatMap((b) => b.entries)).toContainEqual(dev);
  for (const mode of ["unstarted", "ready", "ap-unstarted", "started"] as const)
    expect(SIDEBAR[mode].flatMap((b) => b.entries)).not.toContainEqual(dev);
});
