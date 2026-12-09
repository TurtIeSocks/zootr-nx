import { expect, test } from "vitest";
import { crumbs, ownPane, PLAY_FOLDERS, SIDEBAR } from "@/shell/nav";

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
  expect(Object.keys(PLAY_FOLDERS)).toEqual(["standard", "favorites"]);
  const sections = Object.values(SIDEBAR).flatMap((blocks) =>
    blocks.flatMap((b) =>
      b.entries.flatMap((e) =>
        typeof e === "object" && "section" in e ? [e.section] : [],
      ),
    ),
  );
  expect(sections).not.toContain("test");
});
