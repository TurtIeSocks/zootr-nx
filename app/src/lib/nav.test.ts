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

test("the Dev map is a tab only while Developer Tools are on", () => {
  const dev: Entry = { tab: "DevMap", dev: true };
  expect(shows(dev, false)).toBe(false);
  expect(shows(dev, true)).toBe(true);
  expect(shows({ tab: "Map" }, false)).toBe(true);
  expect(shows({ section: "logs" }, false)).toBe(true);
  expect(shows("groups", false)).toBe(true);
  expect(crumbs("DevMap", "x", "Ganon's Gauntlet")).toEqual([
    "Playthroughs",
    "Ganon's Gauntlet",
    "Dev map",
  ]);
  // Every run view lists it, marked as one the sidebar may hide.
  for (const mode of ["ready", "started"] as const) {
    const entries = SIDEBAR[mode].flatMap((b) => b.entries);
    expect(entries).toContainEqual(dev);
  }
});
