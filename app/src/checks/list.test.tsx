import { cleanup, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { VirtuosoMockContext } from "react-virtuoso";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { row } from "@/checks/fixture";
import { CheckList } from "@/checks/list";
import { listScrolls, revealCheck } from "@/checks/reveal-check";
import { useChecks } from "@/stores/checks";

afterEach(cleanup);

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
