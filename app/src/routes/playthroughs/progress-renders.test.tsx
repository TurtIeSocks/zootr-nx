import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import type { RunRow } from "@/bindings";
import {
  forgetProgress,
  useRunFound,
  useRunPlayed,
} from "@/features/runs/progress";
import { useChecks } from "@/stores/checks";
import { ROUTE, useRoute } from "@/stores/route";
import { runRow, summary } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  clearMocks();
  forgetProgress();
  useRoute.setState(ROUTE);
  useChecks.setState({ id: null, rows: [], done: 0, total: 0 });
});

/** Started runs of seeds 1 to 3, as the Playthroughs list holds them. */
const rows: RunRow[] = [1, 2, 3].map((n) =>
  runRow(
    { id: `run-${n}`, seed: String(n), started: 1 },
    { state: "started", seed: summary({ id: n }) },
  ),
);

/** How often each run's row drew, by run id. */
const drawn: Record<string, number> = {};

test("a found check redraws only the row of the run being followed", () => {
  useRoute.setState({ ...ROUTE, tab: "Play", run: "run-2" });
  act(() => useChecks.setState({ id: 2, done: 1, total: 50 }));
  for (const r of rows) {
    drawn[r.run.id] = 0;
    renderHook(() => {
      useRunFound(r);
      drawn[r.run.id] = (drawn[r.run.id] ?? 0) + 1;
    });
  }
  const before = { ...drawn };
  act(() => useChecks.setState({ done: 2 }));
  act(() => useChecks.setState({ done: 3 }));
  const redrawn = Object.fromEntries(
    Object.entries(drawn).map(([id, n]) => [id, n - (before[id] ?? 0)]),
  );
  expect(redrawn).toEqual({ "run-1": 0, "run-2": 2, "run-3": 0 });
});

test("a found check leaves the hook of the time played alone", () => {
  useRoute.setState({ ...ROUTE, tab: "Play", run: "run-2" });
  act(() => useChecks.setState({ id: 2, done: 1, total: 50 }));
  let draws = 0;
  renderHook(() => {
    useRunPlayed(rows[1] as RunRow);
    draws++;
  });
  const before = draws;
  act(() => useChecks.setState({ done: 2 }));
  act(() => useChecks.setState({ done: 3 }));
  expect(draws - before).toBe(0);
});
