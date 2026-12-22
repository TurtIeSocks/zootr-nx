import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import type { ReactNode } from "react";
import { VirtuosoMockContext } from "react-virtuoso";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import type { Stone } from "@/bindings";
import { listScrolls, revealCheck } from "@/lib/checks/reveal-check";
import { CheckList } from "@/routes/checks/check-list";
import { row } from "@/routes/checks/fixture";
import { FoldAll } from "@/routes/checks/fold-all";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

afterEach(() => {
  cleanup();
  useUi.setPath("checks", {
    query: "",
    filter: "all",
    known: "all",
    sort: "area",
    folds: {},
  });
});

/** A viewport ten rows tall. */
const short = {
  wrapper: ({ children }: { children: ReactNode }) => (
    <VirtuosoMockContext.Provider
      value={{ viewportHeight: 340, itemHeight: 34 }}
    >
      {children}
    </VirtuosoMockContext.Provider>
  ),
};

test("the list draws the rows in view, not every check", () => {
  const rows = Array.from({ length: 500 }, (_, i) =>
    row(String(i), "Kokiri Forest", `Fake check ${i}`),
  );
  useChecks.setState({ rows, loaded: true, id: 7 });
  render(<CheckList />, short);
  expect(screen.getByText("Fake check 0")).toBeTruthy();
  const drawn = screen.getAllByText(/^Fake check \d+$/).length;
  expect(drawn).toBeGreaterThan(0);
  expect(drawn).toBeLessThan(100);
});

test("a check asked for before the list opens is scrolled to once it does", () => {
  // No row draws, so reveal keeps retrying: hold its timers, or one fires
  // after the file's document is gone.
  vi.useFakeTimers();
  onTestFinished(() => {
    vi.clearAllTimers();
    vi.useRealTimers();
  });
  revealCheck("fake-hash");
  const scroll = vi.fn(() => true);
  const stop = listScrolls(scroll);
  expect(scroll).toHaveBeenCalledWith("fake-hash");
  scroll.mockClear();
  // Asked for once: another list opening doesn't scroll to it again.
  stop();
  listScrolls(scroll)();
  expect(scroll).not.toHaveBeenCalled();
});

/** Two areas of two checks each. */
function twoAreas() {
  useChecks.setState({
    rows: [
      row("1", "Fake Woods", "Woods chest"),
      row("2", "Fake Woods", "Woods pot"),
      row("3", "Fake Lake", "Lake chest"),
      row("4", "Fake Lake", "Lake pot"),
    ],
    loaded: true,
    id: 7,
  });
  render(<CheckList />, virtual);
}

const fold = (area: string, altKey = false) =>
  fireEvent.click(screen.getByRole("button", { name: area }), { altKey });

test("an area folds away its checks and keeps its heading", () => {
  twoAreas();
  fold("Fake Woods");
  expect(screen.queryByText("Woods chest")).toBeNull();
  expect(screen.getByText("Lake chest")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Fake Woods" }).ariaExpanded).toBe(
    "false",
  );
  expect(useUi.getPath("checks.folds")).toEqual({ "area Fake Woods": true });
  fold("Fake Woods");
  expect(screen.getByText("Woods chest")).toBeTruthy();
});

test("Option-click folds every area, and opens them again", () => {
  twoAreas();
  fold("Fake Woods", true);
  expect(screen.queryByText("Woods chest")).toBeNull();
  expect(screen.queryByText("Lake chest")).toBeNull();
  fold("Fake Lake", true);
  expect(screen.getByText("Woods chest")).toBeTruthy();
  expect(screen.getByText("Lake chest")).toBeTruthy();
});

test("a search opens folded areas, folds of its own, then puts them back", () => {
  twoAreas();
  fold("Fake Woods");
  act(() => useUi.setPath("checks.query", "chest"));
  expect(screen.getByText("Woods chest")).toBeTruthy();
  expect(screen.queryByText("Woods pot")).toBeNull();
  // Folding while searching works, and lasts only as long as the search.
  fold("Fake Lake");
  expect(screen.queryByText("Lake chest")).toBeNull();
  act(() => useUi.setPath("checks.query", ""));
  expect(screen.queryByText("Woods chest")).toBeNull();
  expect(screen.getByText("Lake chest")).toBeTruthy();
  act(() => useUi.setPath("checks.query", "chest"));
  expect(screen.getByText("Lake chest")).toBeTruthy();
});

test("Expand all and Collapse all fold every section", () => {
  twoAreas();
  render(<FoldAll />);
  fireEvent.click(screen.getByLabelText("Collapse all"));
  expect(screen.queryByText("Woods chest")).toBeNull();
  expect(screen.queryByText("Lake chest")).toBeNull();
  fireEvent.click(screen.getByLabelText("Expand all"));
  expect(screen.getByText("Woods chest")).toBeTruthy();
  expect(screen.getByText("Lake chest")).toBeTruthy();
});

/** A stone at `map`, read or not. */
const stone = (map: string, read: boolean): Stone => ({
  name: `FakeStone_${map}`,
  map,
  read,
  game: false,
  hint: read
    ? {
        area: "Fake Peak",
        folder: "FakePeak",
        place: "",
        item: "Fake Bow",
        hash: null,
        way: null,
      }
    : null,
});

test("the stones follow the filter and search, their bar counting them all", () => {
  useChecks.setState({
    rows: [row("1", "Fake Woods", "Woods chest")],
    stones: [stone("Fake Hill", true), stone("Fake Vale", false)],
    loaded: true,
    id: 7,
  });
  useUi.setPath("checks.folds", { stones: false });
  render(<CheckList />, virtual);
  expect(screen.getByText("1/2")).toBeTruthy();
  act(() => useUi.setPath("checks.filter", "remaining"));
  expect(screen.getByText("Fake Vale")).toBeTruthy();
  expect(screen.queryByText("Fake Hill")).toBeNull();
  act(() => useUi.setPath("checks.filter", "have"));
  expect(screen.getByText("Fake Hill")).toBeTruthy();
  expect(screen.queryByText("Fake Vale")).toBeNull();
  // No stone has a logic status, so Available keeps none.
  act(() => useUi.setPath("checks.filter", "logic"));
  expect(screen.queryByText("Gossip stones")).toBeNull();
  act(() => useUi.setPath("checks.filter", "all"));
  act(() => useUi.setPath("checks.query", "bow"));
  expect(screen.getByText("Fake Hill")).toBeTruthy();
  expect(screen.queryByText("Fake Vale")).toBeNull();
});

test("an excluded check is dimmed and says so, still ticks, and isn't counted", () => {
  const pot = row("2", "Kokiri Forest", "Fake Pot", { checked: true });
  useChecks.setState({
    rows: [
      row("1", "Kokiri Forest", "Fake Chest", { checked: true }),
      { ...pot, spot: { ...pot.spot, excluded: true } },
      row("3", "Kokiri Forest", "Fake Crate"),
    ],
    loaded: true,
    id: 7,
  });
  render(<CheckList />, short);
  expect(screen.getAllByText("Filler only")).toHaveLength(1);
  const dim = screen.getByText("Fake Pot").closest("tr");
  expect(dim?.className).toContain("opacity-55");
  expect(screen.getByText("Fake Chest").closest("tr")?.className).not.toContain(
    "opacity-55",
  );
  const { done, total } = useChecks.getState();
  expect([done, total]).toEqual([1, 2]);
});
