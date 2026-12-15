import { expect, test } from "vitest";
import { landing, lists, modeOf } from "@/shell/mode";
import { ROUTE, type Route } from "@/stores/route";
import { runRow } from "@/test/fixtures";

const route = (over: Partial<Route>): Route => ({ ...ROUTE, ...over });
const started = runRow({ started: 5 }, { state: "started" });
const ready = runRow({}, { state: "ready" });

test("the sidebar's mode follows the run's state and kind", () => {
  expect(modeOf(null, undefined)).toBe("outside");
  expect(modeOf("fake-run", runRow())).toBe("unstarted");
  // Generated, not played: its tracker beside its settings.
  expect(modeOf("fake-run", ready)).toBe("ready");
  expect(modeOf("fake-run", started)).toBe("started");
  expect(modeOf("fake-run", runRow({ kind: { type: "ap", file: "" } }))).toBe(
    "ap-unstarted",
  );
  // A started AP run has its tracker like any other.
  expect(
    modeOf(
      "fake-run",
      runRow({ kind: { type: "ap", file: "" } }, { state: "started" }),
    ),
  ).toBe("started");
  // An AP run's slot file is its seed: no tracker until it's played.
  expect(
    modeOf(
      "fake-run",
      runRow({ kind: { type: "ap", file: "" } }, { state: "ready" }),
    ),
  ).toBe("ap-unstarted");
  // Not read yet.
  expect(modeOf("fake-run", undefined)).toBe("unstarted");
});

test("each mode lists its own Settings pages", () => {
  expect(lists("ready", "Shuffles")).toBe(true);
  expect(lists("ready", "colors")).toBe(true);
  expect(lists("outside", "Shuffles")).toBe(true);
  expect(lists("outside", "targets")).toBe(true);
  expect(lists("unstarted", "Shuffles")).toBe(true);
  expect(lists("unstarted", "targets")).toBe(false);
  expect(lists("ap-unstarted", "Shuffles")).toBe(false);
  expect(lists("ap-unstarted", "plando")).toBe(false);
  expect(lists("ap-unstarted", "locations")).toBe(false);
  expect(lists("unstarted", "locations")).toBe(true);
  expect(lists("ap-unstarted", "colors")).toBe(true);
  expect(lists("outside", "mods")).toBe(true);
  expect(lists("unstarted", "mods")).toBe(true);
  expect(lists("ap-unstarted", "mods")).toBe(true);
  expect(lists("started", "mods")).toBe(false);
  expect(lists("started", "Shuffles")).toBe(false);
  expect(lists("started", "plando")).toBe(false);
  expect(lists("started", "locations")).toBe(false);
  expect(lists("started", "audio")).toBe(true);
  expect(lists("started", "logs")).toBe(true);
});

test("a run that is gone lands on Playthroughs, once the runs are read", () => {
  const saved = route({ tab: "Map", run: "gone" });
  expect(landing(saved, undefined, true)).toEqual({ tab: "Play", run: null });
  expect(landing(saved, undefined, false)).toBeNull();
});

test("a started run refuses the Randomizer pages, and lands on Play", () => {
  const to = (section: string) =>
    landing(
      route({ tab: "Settings", section, run: "fake-run" }),
      started,
      true,
    );
  expect(to("Shuffles")).toEqual({ tab: "Play", run: "fake-run" });
  expect(to("plando")).toEqual({ tab: "Play", run: "fake-run" });
  expect(to("locations")).toEqual({ tab: "Play", run: "fake-run" });
  expect(to("mods")).toEqual({ tab: "Play", run: "fake-run" });
  expect(to("colors")).toBeNull();
  expect(
    landing(
      route({ tab: "Settings", section: "Shuffles", run: "fake-run" }),
      ready,
      true,
    ),
  ).toBeNull();
});

test("the app's own pages leave the run", () => {
  expect(
    landing(
      route({ tab: "Settings", section: "targets", run: "fake-run" }),
      ready,
      true,
    ),
  ).toEqual({ tab: "Settings", run: null });
});

test("outside a run only Play and Settings pages show", () => {
  expect(landing(route({ tab: "Checks" }), undefined, true)).toEqual({
    tab: "Play",
    run: null,
  });
  expect(landing(route({ tab: "Play" }), undefined, true)).toBeNull();
  expect(
    landing(route({ tab: "Settings", section: "Shuffles" }), undefined, true),
  ).toBeNull();
});

test("the Dev map shows whatever the run, and lands on Play once Developer Tools are off", () => {
  for (const run of [null, "fake-run"]) {
    const open = route({ tab: "DevMap", run });
    const row = run === null ? undefined : started;
    expect(landing(open, row, true, true)).toBeNull();
    expect(landing(open, row, true, false)).toEqual({ tab: "Play", run });
  }
});
