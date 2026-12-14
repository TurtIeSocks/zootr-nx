import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CheckList } from "@/routes/checks/check-list";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

/** How often each check's cells drew, by the check's hash. */
const drawn = vi.hoisted(() => ({ cells: {} as Record<string, number> }));
vi.mock("@/features/check-info", async (original) => {
  const real = await original<typeof import("@/features/check-info")>();
  return {
    ...real,
    HintLine: (props: React.ComponentProps<typeof real.HintLine>) => {
      const hash = props.row.spot.hash;
      drawn.cells[hash] = (drawn.cells[hash] ?? 0) + 1;
      return real.HintLine(props);
    },
  };
});

afterEach(() => {
  cleanup();
  useUi.setPath("checks.query", "");
});

const seed = () =>
  useChecks.setState({
    id: 7,
    rows: [
      row("1", "Kokiri Forest", "Front left"),
      row("2", "Kokiri Forest", "Front right"),
      row("3", "Lost Woods", "Stump"),
    ],
    doors: [],
    start: [],
    stones: [],
    elsewhere: [],
    loaded: true,
  });

test("a check collected draws its own cells, not the others'", () => {
  seed();
  render(<CheckList />, virtual);
  expect(Object.keys(drawn.cells).length).toBe(3);
  const before = { ...drawn.cells };
  act(() =>
    useChecks.setState((s) => ({
      rows: s.rows.map((r) =>
        r.spot.hash === "2" ? { ...r, checked: true } : r,
      ),
    })),
  );
  expect(drawn.cells["2"]).toBe((before["2"] ?? 0) + 1);
  expect(drawn.cells["1"]).toBe(before["1"]);
  expect(drawn.cells["3"]).toBe(before["3"]);
});

test("a search that moves a row's place leaves its cells alone", () => {
  seed();
  render(<CheckList />, virtual);
  const before = { ...drawn.cells };
  act(() => useUi.setPath("checks.query", "Stump"));
  expect(drawn.cells["3"]).toBe(before["3"]);
});
