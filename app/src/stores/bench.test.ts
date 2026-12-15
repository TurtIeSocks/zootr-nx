import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { BenchInfo, SeedSource } from "@/bindings";
import { ROUTE, useRoute } from "@/stores/route";

const backend = vi.hoisted(() => ({ version: 0 }));
const benchShuffle = vi.hoisted(() => vi.fn());
const benchHold = vi.hoisted(() => vi.fn());
const benchInstall = vi.hoisted(() => vi.fn());
const mapState = vi.hoisted(() => vi.fn());
const checksState = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@/bindings", () => ({
  STEPS: [],
  commands: {
    benchShuffle,
    benchHold,
    benchInstall,
    mapState,
    checksState,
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
  stop,
  useBench,
} from "@/stores/bench";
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
  });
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

test("a reshuffle with fewer rounds keeps the step in range", async () => {
  await init();
  useBench.setState({ step: 12 });
  benchShuffle.mockImplementationOnce((seed: string | null) =>
    ok<BenchInfo>({ version: 9, seed: seed ?? "1", rounds: 5, millis: 1 }),
  );
  await redo();
  expect(useBench.getState().step).toBe(5);
});
