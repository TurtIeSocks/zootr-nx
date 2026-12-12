import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { useLanding, useMode } from "@/shell/hooks";
import { useTrail } from "@/shell/trail";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { runRow } from "@/test/fixtures";

afterEach(() => {
  cleanup();
  useRoute.setState(ROUTE);
  useRuns.setState({ rows: [], loaded: false });
});

/** Two runs, the first open on its Play page. */
function open() {
  const mine = runRow({ id: "mine", name: "Mine" }, { state: "started" });
  const other = runRow({ id: "other", name: "Other" });
  useRoute.setState({ ...ROUTE, tab: "Play", run: "mine" });
  useRuns.setState({ rows: [mine, other], loaded: true });
  return { mine, other };
}

/** Counts the draws of `use`, and what `change` costs it. */
function draws(use: () => unknown, change: () => void) {
  let n = 0;
  renderHook(() => {
    n++;
    return use();
  });
  const before = n;
  act(change);
  return n - before;
}

test("another run being renamed doesn't draw the open page's breadcrumb", () => {
  const { mine, other } = open();
  const n = draws(useTrail, () =>
    useRuns.setState({
      rows: [mine, { ...other, run: { ...other.run, name: "Renamed" } }],
    }),
  );
  expect(n).toBe(0);
});

/** Renames the open run, which changes neither its mode nor where it lands. */
const renameMine = ({ mine, other }: ReturnType<typeof open>) =>
  useRuns.setState({
    rows: [{ ...mine, run: { ...mine.run, name: "Renamed" } }, other],
  });

test("the open run being renamed doesn't draw the sidebar's mode", () => {
  const runs = open();
  expect(draws(useMode, () => renameMine(runs))).toBe(0);
});

test("the open run being renamed doesn't draw the landing", () => {
  const runs = open();
  expect(draws(useLanding, () => renameMine(runs))).toBe(0);
});

test("the open run being renamed does draw its breadcrumb", () => {
  const { mine, other } = open();
  const n = draws(useTrail, () =>
    useRuns.setState({
      rows: [{ ...mine, run: { ...mine.run, name: "Renamed" } }, other],
    }),
  );
  expect(n).toBe(1);
});
