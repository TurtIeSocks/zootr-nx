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
const benchOpened = vi.hoisted(() => vi.fn());
const benchOpenedRound = vi.hoisted(() => vi.fn());
const benchDetails = vi.hoisted(() => vi.fn());
const mapState = vi.hoisted(() => vi.fn());
const logic = vi.hoisted(() => ({
  version: 1,
  changed: (_: { payload: null }) => {},
}));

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
    benchOpened,
    benchOpenedRound,
    benchDetails,
    devLogic: () =>
      Promise.resolve({
        status: "ok",
        data: { disk: true, error: null, rules: {}, version: logic.version },
      }),
    devLogicWatch: () => Promise.resolve(),
    checksDetails: () =>
      Promise.resolve({
        status: "ok",
        data: { steps: [], ages: [], room: null },
      }),
    mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
    mapHere: () => Promise.resolve({ status: "ok", data: null }),
    mapUnseen: () =>
      Promise.resolve({ status: "ok", data: { unmapped: [], unvisited: [] } }),
    gameClock: () => Promise.resolve({ status: "error", error: "no game" }),
    status: () =>
      Promise.resolve({ status: "ok", data: { game: true, targets: [] } }),
    history: () => Promise.resolve({ status: "ok", data: {} }),
    plandoPins: () => Promise.resolve({ status: "error", error: "no pins" }),
    devMapParts: () => Promise.resolve({ status: "ok", data: [] }),
    devShortcuts: () => Promise.resolve({ status: "ok", data: [] }),
  },
  events: {
    devLogicChanged: {
      listen: (cb: typeof logic.changed) => {
        logic.changed = cb;
        return Promise.resolve(() => {});
      },
    },
  },
}));

import { DevMap } from "@/routes/dev-map/dev-map";
import { useBench } from "@/stores/bench";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useMap } from "@/stores/map";
import { ROUTE, useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";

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
      unshuffled: [],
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
    everything: false,
    chain: [],
    round: [],
  });
});

/** The tab, on Fake Field, with the first bench seed drawn. */
async function open() {
  render(<DevMap />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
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

test("⌘⇧D turns debug on and off here too", async () => {
  await open();
  const before = useUi.getState().mapDev;
  const press = () =>
    fireEvent.keyDown(window, { key: "D", metaKey: true, shiftKey: true });
  act(() => useConfig.setPath("config.dev_tools", true));
  press();
  expect(useUi.getState().mapDev).toBe(!before);
  press();
  expect(useUi.getState().mapDev).toBe(before);
  act(() => useConfig.setPath("config.dev_tools", false));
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

test("a logic file saved while held leaves the bench, the pick and the map as they are", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Hold" }));
  await waitFor(() => expect(benchHold).toHaveBeenLastCalledWith(true));
  fireEvent.click(pin("Near, Available"));
  logic.version = 2;
  await act(async () => logic.changed({ payload: null }));
  expect(await screen.findByText(/reshuffle\?/i)).toBeTruthy();
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  expect(useChecks.getState().picked).toBe("1");
  expect(screen.getByRole("img", { name: "Map of Fake Field" })).toBeTruthy();
});

test("Install this seed installs the bench, and its tip says which logic it uses", async () => {
  await open();
  const install = screen.getByRole("button", { name: /Install this seed/ });
  fireEvent.focus(install);
  expect((await screen.findByRole("tooltip")).textContent).toMatch(
    /the logic the app started with/,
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
      unshuffled: [],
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
    screen.getByRole("button", { name: /^Fake Field:/ }).textContent;
  expect(left()).toBe("4");
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(left()).toBe("3");
  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  expect(left()).toBe("2");
});

/** The Hookshot in Kakariko opens the Longshot in the keep, which opens a
 * check back in the field: a chain that crosses maps and comes back. */
const hookshot = row("1", "Kakariko Village", "Dampe's race", {
  status: "in_logic",
});
const longshot = row("2", "Water Temple", "Boss chest", {
  status: "in_logic",
});
const reward = row("3", "Kakariko Village", "Reward", { status: "in_logic" });
const chained = [hookshot, longshot, reward].map((r, i) => ({
  ...r,
  spot: {
    ...r.spot,
    round: i + 1,
    item_name: ["Hookshot", "Longshot", "Fake Prize"][i],
  },
}));

const opens = (check: string, by: string | "Start") => ({
  check,
  by: [[by === "Start" ? "Start" : { Check: by }, "All"]],
});
const chains: Record<string, unknown[]> = {
  "1": [opens("1", "Start")],
  "2": [opens("2", "1"), opens("1", "Start")],
  "3": [opens("3", "2"), opens("2", "1"), opens("1", "Start")],
};

/** The tab with the three checks, the middle one in the keep, on the field. */
async function openChained() {
  mapState.mockImplementation((_: SeedSource) =>
    ok(
      state({
        id: null,
        pins: [
          markAt("1", "FakeField_Child", 10, 10),
          markAt("2", "FakeKeep", 5, 5, "1F"),
          markAt("3", "FakeField_Child", 60, 30),
        ],
      }),
    ),
  );
  checksState.mockImplementation((_: SeedSource) =>
    ok({
      id: null,
      rows: chained,
      unshuffled: [],
      doors: [],
      start: [],
      stones: [],
      elsewhere: [],
      unreached: [[], []],
    }),
  );
  benchShuffle.mockImplementation((seed: string | null) =>
    ok({ version: 1, seed: seed ?? "777", rounds: 3, millis: 1 }),
  );
  benchOpened.mockImplementation((hash: string) => ok(chains[hash] ?? []));
  benchDetails.mockImplementation(() =>
    ok({ steps: [], ages: [], room: null }),
  );
  benchOpenedRound.mockImplementation((round: number) =>
    ok(round === 1 ? [] : [chains[String(round)]?.[0]]),
  );
  await open();
}

const arrows = () => document.querySelectorAll("[data-arrow]").length;
const badge = (name: string) =>
  screen.queryByRole("button", { name: `Chain goes on in ${name}` });

test("a Longshot check shows its Hookshot parent across maps, in the keep and back", async () => {
  await openChained();
  expect(arrows()).toBe(0);
  fireEvent.click(pin("Reward, unknown"));
  // In the field: the Longshot's check is in the keep, so both arrows that
  // reach it stop at the edge, at one badge naming the keep.
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Chain goes on in Fake Keep 1F",
    }),
  );
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  // The chain is kept: in the keep, the Longshot check's two arrows go back
  // to the field.
  expect(arrows()).toBe(2);
  expect(badge("Fake Field")).toBeTruthy();
  expect(badge("Fake Keep 1F")).toBeNull();
  fireEvent.click(badge("Fake Field") as HTMLElement);
  await screen.findByRole("img", { name: "Map of Fake Field" });
  expect(badge("Fake Keep 1F")).toBeTruthy();
});

test("on the world map, the chain's arrows join the areas", async () => {
  await openChained();
  fireEvent.click(pin("Reward, unknown"));
  await screen.findByRole("button", { name: "Chain goes on in Fake Keep 1F" });
  fireEvent.click(screen.getByRole("button", { name: /^Back to/ }));
  await screen.findByRole("img", { name: "World map" });
  // The field to the keep and the keep to the field, each once.
  await waitFor(() => expect(arrows()).toBe(2));
});

test("the picked check's card lists the chain as text, the first check to this one", async () => {
  await openChained();
  fireEvent.click(pin("Reward, unknown"));
  expect(
    await screen.findByText(
      "Hookshot (Kakariko Village, Dampe's race) → Longshot (Water Temple, Boss chest) → this",
    ),
  ).toBeTruthy();
});

test("the picked check's card reads its whole way in from the bench", async () => {
  await openChained();
  const step = {
    from: "Fake Moat",
    to: "Fake Courtyard",
    words: "hover-jump",
    met: false,
    items: [],
    reach: false,
    flag: null,
  };
  benchDetails.mockImplementation(() =>
    ok({
      steps: [step],
      ages: [{ age: "Child", items: ["Kokiri's Feather"] }],
      room: "Fake Courtyard",
    }),
  );
  fireEvent.click(pin("Reward, unknown"));
  expect(await screen.findByText("Enter Fake Courtyard")).toBeTruthy();
  expect(benchDetails).toHaveBeenCalled();
});

test("Everything draws what opened the round the slider lights next, a step at a time", async () => {
  await openChained();
  fireEvent.click(screen.getByRole("checkbox", { name: "Everything" }));
  await waitFor(() => expect(benchOpenedRound).toHaveBeenLastCalledWith(1));
  // Round 1 opens from the start: no arrow, and no chain is picked.
  expect(arrows()).toBe(0);
  expect(benchOpened).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  await waitFor(() => expect(benchOpenedRound).toHaveBeenLastCalledWith(2));
  // Round 2's Longshot check is in the keep: the Hookshot's arrow leaves.
  expect(
    await screen.findByRole("button", {
      name: "Chain goes on in Fake Keep 1F",
    }),
  ).toBeTruthy();
  expect(arrows()).toBe(1);

  fireEvent.click(screen.getByRole("button", { name: "Next sphere" }));
  await waitFor(() => expect(benchOpenedRound).toHaveBeenLastCalledWith(3));
  // Round 3's check opens from the keep: one arrow still, the step's own.
  await waitFor(() => expect(arrows()).toBe(1));
  expect(benchOpenedRound).toHaveBeenCalledTimes(3);

  fireEvent.click(screen.getByRole("checkbox", { name: "Everything" }));
  await waitFor(() => expect(arrows()).toBe(0));
});
