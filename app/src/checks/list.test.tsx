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
import { row } from "@/checks/fixture";
import { CheckList } from "@/checks/list";
import { listScrolls, revealCheck } from "@/checks/reveal-check";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

afterEach(() => {
  cleanup();
  useUi.setPath("checks", { query: "", filter: "all", folds: {} });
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

test("a search shows what matches in a folded area", () => {
  twoAreas();
  fold("Fake Woods");
  act(() => useUi.setPath("checks.query", "chest"));
  expect(screen.getByText("Woods chest")).toBeTruthy();
  expect(screen.queryByText("Woods pot")).toBeNull();
  act(() => useUi.setPath("checks.query", ""));
  expect(screen.queryByText("Woods chest")).toBeNull();
});
