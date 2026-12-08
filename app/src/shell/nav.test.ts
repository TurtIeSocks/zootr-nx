import { expect, test } from "vitest";
import { crumbs } from "@/shell/nav";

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

test("outside a run the defaults' pages are Global, the app's App", () => {
  expect(crumbs("Play", "x")).toEqual(["Playthroughs"]);
  expect(crumbs("Settings", "Shuffles")).toEqual(["Global", "Shuffles"]);
  expect(crumbs("Settings", "plando")).toEqual(["Global", "Plando"]);
  expect(crumbs("Settings", "targets")).toEqual(["App", "Targets"]);
});
