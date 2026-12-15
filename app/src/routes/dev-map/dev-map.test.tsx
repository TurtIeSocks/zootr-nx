import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Row, SeedSource } from "@/bindings";
import { pin as markAt, state } from "@/features/map-view/fixture";
import { row } from "@/routes/checks/fixture";

const benchShuffle = vi.hoisted(() => vi.fn());
const benchHold = vi.hoisted(() => vi.fn());
const benchInstall = vi.hoisted(() => vi.fn());
const checksState = vi.hoisted(() => vi.fn());
const mapState = vi.hoisted(() => vi.fn());
const logic = vi.hoisted(() => ({ version: 1 }));

vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<typeof import("@tauri-apps/api/core")>()),
  Channel: class {},
}));
vi.mock("@/bindings", () => ({
  STEPS: [],
  commands: {
    benchShuffle,
    benchHold,
    benchInstall,
    mapState,
    checksState,
    devLogic: () =>
      Promise.resolve({
        status: "ok",
        data: { disk: true, error: null, rules: {}, version: logic.version },
      }),
    checksDetails: () =>
      Promise.resolve({ status: "ok", data: { steps: [], ages: [] } }),
    mapHere: () => Promise.resolve({ status: "ok", data: null }),
    mapUnseen: () =>
      Promise.resolve({ status: "ok", data: { unmapped: [], unvisited: [] } }),
    gameClock: () => Promise.resolve({ status: "error", error: "no game" }),
    status: () =>
      Promise.resolve({ status: "ok", data: { game: true, targets: [] } }),
    history: () => Promise.resolve({ status: "ok", data: {} }),
  },
  events: {},
}));

import { DevMap } from "@/routes/dev-map/dev-map";
import { useBench } from "@/stores/bench";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useMap } from "@/stores/map";
import { ROUTE, useRoute } from "@/stores/route";

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

/** A bench row: in logic where the playthrough reaches it, in `round`. */
const bench = (
  hash: string,
  name: string,
  round: number | null,
  reached = true,
): Row => {
  const r = row(hash, "Fake Field", name, {
    status: reached ? "in_logic" : "unknown",
    got: { kind: "trap" },
  });
  return { ...r, spot: { ...r.spot, round } };
};

const rows = [
  bench("1", "Near", 1),
  bench("2", "Far", 2),
  bench("3", "Gift", null),
  bench("4", "Lost", null, false),
];

beforeEach(() => {
  let version = 0;
  benchShuffle.mockImplementation((seed: string | null) =>
    ok({ version: ++version, seed: seed ?? "777", rounds: 2, millis: 321 }),
  );
  benchHold.mockResolvedValue(undefined);
  benchInstall.mockImplementation(() => ok({ custom_files: [] }));
  mapState.mockImplementation((_: SeedSource) =>
    ok(
      state({
        id: null,
        pins: [
          markAt("1", "FakeField_Child", 10, 10),
          markAt("2", "FakeField_Child", 50, 50),
          markAt("3", "FakeField_Child", 30, 20),
          markAt("4", "FakeField_Child", 70, 40),
        ],
      }),
    ),
  );
  checksState.mockImplementation((_: SeedSource) =>
    ok({
      id: null,
      rows,
      doors: [],
      start: [],
      stones: [],
      elsewhere: [],
      unreached: [[], []],
    }),
  );
  useRoute.setState({ ...ROUTE, tab: "DevMap", run: "fake-run" });
  useConfig.setPath("config.dev_tools", true);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  logic.version = 1;
  useRoute.setState(ROUTE);
  useConfig.setPath("config.dev_tools", false);
  useConfig.setPath("config.settings", {});
  useChecks.setState({ loaded: false, id: null, rows: [], picked: null });
  useMap.setState({ loaded: false, state: null });
  useBench.setState({
    ready: false,
    step: 0,
    hero: false,
    hold: false,
    stale: false,
    seed: null,
    version: 0,
    logic: null,
  });
});

/** The tab, on Fake Field, with the first bench seed drawn. */
async function open() {
  render(<DevMap />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: "Fake Field" }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

const pin = (name: string) => screen.getByRole("button", { name });

test("it draws the bench seed, loaded as the bench, with its seed and time", async () => {
  await open();
  expect(benchShuffle).toHaveBeenCalledExactlyOnceWith(null);
  expect(mapState).toHaveBeenLastCalledWith("Bench");
  expect(checksState).toHaveBeenLastCalledWith("Bench");
  expect(screen.getByText("Seed 777 · 321 ms")).toBeTruthy();
  // Every check shows, whatever the Checks tab's filter says.
  expect(pin("Near, Available")).toBeTruthy();
  expect(pin("Far, unknown")).toBeTruthy();
  expect(pin("Gift, Available")).toBeTruthy();
  expect(pin("Lost, Never reached")).toBeTruthy();
});

test("the slider collects a round at a time, and a collected pin shows what it held", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(pin("Near, Done, found Item in Near")).toBeTruthy();
  expect(pin("Far, Available")).toBeTruthy();
  expect(screen.getByText("Round 1 of 2")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(pin("Far, Done, found Item in Far")).toBeTruthy();
  expect(
    (
      screen.getByRole("button", {
        name: "Next sphere",
      }) as HTMLButtonElement
    ).getAttribute("aria-disabled"),
  ).toBe("true");
  fireEvent.click(screen.getByRole("button", { name: "Previous sphere" }));
  expect(pin("Far, Available")).toBeTruthy();
});

test("Reshuffle rolls a new seed", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Reshuffle" }));
  await waitFor(() => expect(benchShuffle).toHaveBeenCalledTimes(2));
  expect(benchShuffle).toHaveBeenLastCalledWith(null);
});

test("⌘⇧R rolls a new seed, ⌘R alone doesn't", async () => {
  await open();
  fireEvent.keyDown(window, { key: "r", metaKey: true });
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  fireEvent.keyDown(window, { key: "R", metaKey: true, shiftKey: true });
  await waitFor(() => expect(benchShuffle).toHaveBeenCalledTimes(2));
});

test("held, a settings change says it's stale, and a click shuffles the seed held", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Hold" }));
  await waitFor(() => expect(benchHold).toHaveBeenLastCalledWith(true));
  act(() => useConfig.setPath("config.settings", { fake: 1 }));
  fireEvent.click(await screen.findByText(/settings changed: reshuffle\?/i));
  await waitFor(() => expect(benchShuffle).toHaveBeenCalledTimes(2));
  expect(benchShuffle).toHaveBeenLastCalledWith("777");
  await waitFor(() =>
    expect(screen.queryByText(/settings changed: reshuffle\?/i)).toBeNull(),
  );
});

test("a logic change on disk reshuffles the seed held", async () => {
  await open();
  logic.version = 2;
  await act(async () => {
    window.dispatchEvent(new Event("focus"));
  });
  await waitFor(() => expect(benchShuffle).toHaveBeenCalledTimes(2), {
    timeout: 2000,
  });
  expect(benchShuffle).toHaveBeenLastCalledWith("777");
});

test("Install this seed installs the bench, and its tip says it uses the built-in logic", async () => {
  await open();
  const install = screen.getByRole("button", { name: /Install this seed/ });
  fireEvent.focus(install);
  expect((await screen.findByRole("tooltip")).textContent).toMatch(
    /built-in logic/,
  );
  fireEvent.click(install);
  await waitFor(() => expect(benchInstall).toHaveBeenCalledTimes(1));
});

test("Hero only steps through the rounds with a hero check", async () => {
  const hero = (r: Row): Row => ({ ...r, spot: { ...r.spot, hero: true } });
  checksState.mockImplementation(() =>
    ok({
      id: null,
      rows: [rows[0], hero(rows[1] as Row), ...rows.slice(2)],
      doors: [],
      start: [],
      stones: [],
      elsewhere: [],
      unreached: [[], []],
    }),
  );
  await open();
  fireEvent.click(screen.getByRole("checkbox", { name: "Hero only" }));
  expect(screen.getByText("Hero item 0 of 1")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(pin("Near, Done, found Item in Near")).toBeTruthy();
  expect(pin("Far, Done, found Item in Far")).toBeTruthy();
});

test("the world map's area badges count what's left at the step", async () => {
  render(<DevMap />);
  await screen.findByRole("img", { name: "World map" });
  const left = () =>
    screen.getByRole("button", { name: "Fake Field" }).textContent;
  expect(left()).toBe("4");
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(left()).toBe("3");
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(left()).toBe("2");
});
