import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { BenchInfo, SeedSource } from "@/bindings";
import { ROUTE, useRoute } from "@/stores/route";

const backend = vi.hoisted(() => ({ version: 0 }));
const benchShuffle = vi.hoisted(() => vi.fn());
const benchHold = vi.hoisted(() => vi.fn());
const benchInstall = vi.hoisted(() => vi.fn());
const mapState = vi.hoisted(() => vi.fn());
const checksState = vi.hoisted(() => vi.fn());
const benchOpened = vi.hoisted(() => vi.fn());
const benchOpenedRound = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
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
    status: async () => ({ status: "ok", data: { game: true, targets: [] } }),
    history: async () => ({ status: "ok", data: {} }),
  },
  events: {},
}));

import {
  followLogic,
  init,
  lock,
  redo,
  roll,
  setEverything,
  setStep,
  stop,
  useBench,
} from "@/stores/bench";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";

const ok = <T>(data: T) => Promise.resolve({ status: "ok" as const, data });

const settle = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.useFakeTimers();
  backend.version = 0;
  benchShuffle.mockImplementation((seed: string | null) =>
    ok<BenchInfo>({
      version: ++backend.version,
      seed: seed ?? "424242",
      rounds: 12,
      millis: 300,
    }),
  );
  benchHold.mockImplementation(() => Promise.resolve());
  mapState.mockImplementation((_: SeedSource) => ok({}));
  checksState.mockImplementation((_: SeedSource) => ok({ rows: [] }));
  benchOpened.mockImplementation((hash: string) =>
    ok([{ check: hash, by: ["Start", "All"] }]),
  );
  benchOpenedRound.mockImplementation((round: number) =>
    ok([{ check: `round ${round}`, by: [] }]),
  );
  useRoute.setState({ ...ROUTE, tab: "DevMap", run: "fake-run" });
});

afterEach(() => {
  stop();
  vi.useRealTimers();
  vi.clearAllMocks();
  useRoute.setState(ROUTE);
  useConfig.setPath("config.settings", {});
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
  useChecks.setState({ loaded: false, id: null, rows: [], picked: null });
});

const change = (n: number) => useConfig.setPath("config.settings", { fake: n });

test("a settings change redraws the pins with the same seed, no reinstall", async () => {
  await init();
  expect(benchShuffle).toHaveBeenCalledExactlyOnceWith(null);
  expect(useBench.getState().seed).toBe("424242");
  expect(mapState).toHaveBeenLastCalledWith("Bench");
  expect(checksState).toHaveBeenLastCalledWith("Bench");
  const drawn = checksState.mock.calls.length;

  change(1);
  await vi.advanceTimersByTimeAsync(299);
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(1);

  expect(benchShuffle).toHaveBeenCalledTimes(2);
  expect(benchShuffle).toHaveBeenLastCalledWith("424242");
  expect(useBench.getState().version).toBe(2);
  expect(checksState.mock.calls.length).toBeGreaterThan(drawn);
  expect(benchInstall).not.toHaveBeenCalled();
});

test("quick changes make one shuffle, after the last", async () => {
  await init();
  change(1);
  await vi.advanceTimersByTimeAsync(200);
  change(2);
  await vi.advanceTimersByTimeAsync(200);
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(100);
  expect(benchShuffle).toHaveBeenCalledTimes(2);
});

test("held, a change marks the bench stale and shuffles nothing", async () => {
  await init();
  await lock(true);
  expect(benchHold).toHaveBeenLastCalledWith(true);
  change(1);
  await vi.advanceTimersByTimeAsync(1000);
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  expect(useBench.getState().stale).toBe(true);
  // Letting go takes the change, with the seed it held.
  await lock(false);
  await settle();
  expect(benchShuffle).toHaveBeenLastCalledWith("424242");
  expect(useBench.getState().stale).toBe(false);
});

test("Reshuffle rolls a new seed, and a lock stays on through it", async () => {
  await init();
  await lock(true);
  benchHold.mockClear();
  await roll();
  expect(benchShuffle).toHaveBeenLastCalledWith(null);
  // The backend keeps a held seed, so the lock lifts for the roll only.
  expect(benchHold.mock.calls).toEqual([[false], [true]]);
});

test("coming back to the tab takes the settings changed while it was away", async () => {
  await init();
  stop();
  change(1);
  await vi.advanceTimersByTimeAsync(1000);
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  await init();
  await settle();
  expect(benchShuffle).toHaveBeenCalledTimes(2);
  expect(benchShuffle).toHaveBeenLastCalledWith("424242");
});

test("a visit left and come back to while it loads ends ready, with one shuffle", async () => {
  // The first visit's map comes in last, as a slow load does.
  let draw: () => void = () => {};
  mapState.mockImplementationOnce(
    () =>
      new Promise((done) => {
        draw = () => done({ status: "ok", data: {} });
      }),
  );
  const first = init();
  await settle();
  // Left and come back to at once: React's dev mode mounts each page twice.
  stop();
  const again = init();
  await settle();
  draw();
  await first;
  await again;
  await settle();
  expect(useBench.getState().ready).toBe(true);
  expect(benchShuffle).toHaveBeenCalledTimes(1);
});

test("logic changing on disk reshuffles the same way, the first read does not", async () => {
  await init();
  followLogic(1);
  await vi.advanceTimersByTimeAsync(1000);
  expect(benchShuffle).toHaveBeenCalledTimes(1);
  followLogic(2);
  await vi.advanceTimersByTimeAsync(300);
  expect(benchShuffle).toHaveBeenCalledTimes(2);
  expect(benchShuffle).toHaveBeenLastCalledWith("424242");
});

test("reshuffles asked for while one runs are one", async () => {
  await init();
  let finish = () => {};
  benchShuffle.mockImplementationOnce(async (seed: string) => {
    await new Promise<void>((done) => {
      finish = done;
    });
    return ok<BenchInfo>({ version: 9, seed, rounds: 12, millis: 1 });
  });
  const running = redo();
  await settle();
  const after = [redo(), redo(), redo()];
  finish();
  await Promise.all([running, ...after]);
  // The first draw, the one that ran, and one for the three.
  expect(benchShuffle).toHaveBeenCalledTimes(3);
});

test("a reshuffle with fewer rounds keeps the step in range", async () => {
  await init();
  useBench.setState({ step: 12 });
  benchShuffle.mockImplementationOnce((seed: string | null) =>
    ok<BenchInfo>({ version: 9, seed: seed ?? "1", rounds: 5, millis: 1 }),
  );
  await redo();
  expect(useBench.getState().step).toBe(5);
});

/** A bench row in `round`, for the slider to step over. */
const inRound = (hash: string, round: number) => ({
  spot: { hash, round, hero: false },
  status: "in_logic",
});

/** What the checks' load answers with, over `rows`. */
const loaded = (...rows: ReturnType<typeof inRound>[]) =>
  ok({
    id: null,
    rows,
    doors: [],
    start: [],
    stones: [],
    elsewhere: [],
    unreached: [[], []],
  });

test("a picked check's chain is asked once the seed is drawn, again for a new pick or seed", async () => {
  checksState.mockImplementation(() =>
    loaded(inRound("7", 1), inRound("8", 2)),
  );
  await init();
  expect(benchOpened).not.toHaveBeenCalled();
  useChecks.setPath("picked", "7");
  await settle();
  expect(benchOpened).toHaveBeenCalledExactlyOnceWith("7");
  expect(useBench.getState().chain).toEqual([
    { check: "7", by: ["Start", "All"] },
  ]);
  useChecks.setPath("picked", "8");
  await settle();
  expect(benchOpened).toHaveBeenLastCalledWith("8");
  await roll();
  await settle();
  expect(benchOpened).toHaveBeenCalledTimes(3);
  expect(benchOpened).toHaveBeenLastCalledWith("8");
  // A pick that isn't a check on the seed (a stone, a room) has no chain.
  useChecks.setPath("picked", "stone:Fake");
  await settle();
  expect(benchOpened).toHaveBeenCalledTimes(3);
  expect(useBench.getState().chain).toEqual([]);
});

test("Everything asks for the round the slider lights next, and only while it's on", async () => {
  checksState.mockImplementation(() =>
    loaded(inRound("7", 1), inRound("8", 2)),
  );
  await init();
  await settle();
  expect(benchOpenedRound).not.toHaveBeenCalled();
  setEverything(true);
  await settle();
  expect(benchOpenedRound).toHaveBeenCalledExactlyOnceWith(1);
  expect(useBench.getState().round).toEqual([{ check: "round 1", by: [] }]);
  setStep(1);
  await settle();
  expect(benchOpenedRound).toHaveBeenLastCalledWith(2);
  setStep(2);
  await settle();
  expect(useBench.getState().round).toEqual([{ check: "round 3", by: [] }]);
  setEverything(false);
  await settle();
  expect(useBench.getState().round).toEqual([]);
  expect(benchOpenedRound).toHaveBeenCalledTimes(3);
});
