import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import {
  forgetProgress,
  useRunFound,
  useRunPlayed,
  useRunTotal,
} from "@/features/runs/progress";
import { useChecks } from "@/stores/checks";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  forgetProgress();
  useRoute.setState(ROUTE);
  useChecks.setState({ id: null, rows: [], done: 0, total: 0 });
  useSeeds.setPath("status", { game: false, targets: [] });
});

/** What the hooks give for `row`, as one record. */
function useProgress(row: RunRow) {
  const found = useRunFound(row);
  const total = useRunTotal(row);
  const played = useRunPlayed(row);

  return found === undefined || total === undefined
    ? undefined
    : { found, total, played };
}

/** A started run of seed 4. */
const started = (): RunRow =>
  runRow(
    { seed: "4", started: 1, target: "FakeTarget" },
    { state: "started", seed: summary({ id: 4 }) },
  );

/** The save says 214 of 1709, 3 h 12 m in. */
const save = () =>
  vi.spyOn(commands, "runProgress").mockResolvedValue({
    status: "ok",
    data: { found: 214, total: 1709, rewards: 3, songs: 6, played: 11_520 },
  });

/** The tracker holds seed 4 with `done` of `total` checks. */
const tracker = (done: number, total: number) =>
  act(() => useChecks.setState({ id: 4, done, total }));

test("on Home a tracker left on the run's seed with no checks read doesn't replace the save", async () => {
  save();
  const row = started();
  tracker(0, 0);
  const { result } = renderHook(() => useProgress(row));
  await waitFor(() => expect(result.current?.found).toBe(214));
  expect(result.current).toMatchObject({ total: 1709, played: 11_520 });
});

test("on Home a tracker not following the run, with checks loaded, doesn't replace the save", async () => {
  save();
  const row = started();
  tracker(2, 1709);
  const { result } = renderHook(() => useProgress(row));
  await waitFor(() => expect(result.current?.found).toBe(214));
});

test("a tracker following the run on its own page counts live, ahead of the save", async () => {
  save();
  const row = started();
  useRoute.setState({ ...ROUTE, tab: "Play", run: "fake-run" });
  tracker(230, 1709);
  const { result } = renderHook(() => useProgress(row));
  await waitFor(() => expect(result.current?.found).toBe(230));
  expect(result.current).toMatchObject({ total: 1709, played: 11_520 });
});

test("the open page's tracker with no checks read yet shows the save", async () => {
  save();
  const row = started();
  useRoute.setState({ ...ROUTE, tab: "Play", run: "fake-run" });
  tracker(0, 0);
  const { result } = renderHook(() => useProgress(row));
  await waitFor(() => expect(result.current?.found).toBe(214));
});

test("on Home the run playing counts live", async () => {
  save();
  const row = started();
  act(() =>
    useSeeds.setPath("status", {
      game: false,
      targets: [
        {
          name: "FakeTarget",
          running: true,
          run: "fake-run",
        } as never,
      ],
    }),
  );
  tracker(231, 1709);
  const { result } = renderHook(() => useProgress(row));
  await waitFor(() => expect(result.current?.found).toBe(231));
});

test("on Home another run's game playing leaves this run's save read", async () => {
  save();
  const row = started();
  act(() =>
    useSeeds.setPath("status", {
      game: false,
      targets: [
        { name: "FakeTarget", running: true, run: "other-run" } as never,
      ],
    }),
  );
  tracker(3, 1709);
  const { result } = renderHook(() => useProgress(row));
  await waitFor(() => expect(result.current?.found).toBe(214));
});
