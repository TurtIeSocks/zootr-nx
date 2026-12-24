import { expect, test } from "vitest";
import { full } from "@/lib/config";
import {
  changesAnything,
  NO_PANES,
  named,
  PANE_OF,
  type PaneBase,
  paneChanges,
  resetPane,
} from "@/lib/drift";

const base: PaneBase = {
  colors: { hair: "random", bow: { hex: "#112233" } },
  audio: { pools: { area: "shuffle" }, tracks: { market: "vanilla" } },
  place: { 7: "Item_A" },
  exclude: ["KF Fake Chest"],
  season: "winter",
  christmas_lights: false,
};

test("a palette, a pool, a track, a pin and an exclusion each count once", () => {
  const config = full({
    colors: { hair: "random", bow: { hex: "#445566" } },
    audio: { pools: { area: "random" } },
    place: { 7: "Item_A", 8: "Item_B" },
    exclude: ["KF Fake Chest", "KF Fake Pot"],
    season: "winter",
  });
  expect(paneChanges(base, config)).toEqual([
    {
      kind: "palette",
      key: "bow",
      before: { hex: "#112233" },
      after: { hex: "#445566" },
    },
    { kind: "pool", key: "area", before: "shuffle", after: "random" },
    { kind: "track", key: "market", before: "vanilla", after: undefined },
    { kind: "pin", key: "8", before: undefined, after: "Item_B" },
    {
      kind: "excluded",
      key: "KF Fake Pot",
      before: undefined,
      after: "excluded",
    },
  ]);
});

test("vanilla palettes and pools are unset, as the backend reads them", () => {
  const config = full({
    colors: { hair: "vanilla" },
    audio: { pools: { area: "vanilla" } },
  });
  expect(paneChanges(NO_PANES, config)).toEqual([]);
});

test("each pane resets to the base, a locked palette keeping its pick", () => {
  const config = full({
    colors: { bow: "random", hearts: { hex: "#ff0000" } },
    color_locks: ["bow", "hair"],
    audio: { pools: { battle: "random" } },
    place: { 9: "Item_C" },
    exclude: ["KF Fake Pot"],
  });
  const apply = (
    pane: "colors" | "audio" | "plando" | "locations",
    to: PaneBase,
  ) => resetPane(pane, to)(config);
  expect(apply("colors", base).colors).toEqual({ bow: "random" });
  expect(apply("colors", NO_PANES).colors).toEqual({ bow: "random" });
  expect(apply("audio", base).audio).toEqual(base.audio);
  expect(apply("audio", NO_PANES).audio).toEqual({});
  expect(apply("plando", base).place).toEqual(base.place);
  expect(apply("plando", NO_PANES).place).toEqual({});
  expect(apply("locations", base).exclude).toEqual(base.exclude);
  expect(apply("locations", NO_PANES).exclude).toEqual([]);
});

test("a reset that lands where the config is changes nothing", () => {
  const config = full({ ...base, color_locks: [] });
  expect(changesAnything(resetPane("colors", base), config)).toBe(false);
  expect(changesAnything(resetPane("plando", base), config)).toBe(false);
  expect(changesAnything(resetPane("locations", base), config)).toBe(false);
  expect(changesAnything(resetPane("plando", NO_PANES), config)).toBe(true);
  expect(changesAnything(resetPane("locations", NO_PANES), config)).toBe(true);
});

test("a season counts once, and resets with the colors", () => {
  const config = full({ ...base, season: "random" });
  expect(paneChanges(base, config)).toEqual([
    { kind: "season", key: "season", before: "winter", after: "random" },
  ]);
  expect(PANE_OF.season).toBe("colors");
  expect(resetPane("colors", base)(config).season).toBe("winter");
  expect(resetPane("colors", NO_PANES)(config).season).toBe("vanilla");
});

test("a locked season holds against a reset", () => {
  const config = full({ season: "winter", color_locks: ["season"] });
  expect(resetPane("colors", NO_PANES)(config)).toEqual({
    colors: {},
    season: "winter",
    christmas_lights: false,
  });
});

test("a source that names no season leaves the one picked", () => {
  const config = full({ season: "winter" });
  expect(named({ colors: {} }, config).season).toBe("winter");
});

test("Christmas lights count once, and reset with the colors", () => {
  const config = full({ ...base, christmas_lights: true });
  expect(paneChanges(base, config)).toEqual([
    { kind: "lights", key: "christmas-lights", before: false, after: true },
  ]);
  expect(PANE_OF.lights).toBe("colors");
  expect(resetPane("colors", base)(config).christmas_lights).toBe(false);
});

test("locked lights hold against a reset", () => {
  const config = full({
    christmas_lights: true,
    color_locks: ["christmas-lights"],
  });
  expect(resetPane("colors", NO_PANES)(config).christmas_lights).toBe(true);
});

test("a source that says nothing of the lights leaves them as they are", () => {
  const config = full({ christmas_lights: true });
  expect(named({ colors: {} }, config).christmas_lights).toBe(true);
  const off = named({ christmas_lights: false }, config);
  expect(off.christmas_lights).toBe(false);
});
