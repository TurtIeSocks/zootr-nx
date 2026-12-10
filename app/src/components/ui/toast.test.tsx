import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Toaster } from "@/components/ui/toast";
import { SHOWN_MS, toast } from "@/lib/toast";
import { useReport } from "@/stores/report";

const appLogWrite = vi.fn((..._: unknown[]) => Promise.resolve());
vi.mock("@/bindings", () => ({
  commands: { appLogWrite: (...args: unknown[]) => appLogWrite(...args) },
}));

/** What each toast on screen says. Radix repeats them for screen readers
 * elsewhere, so only the cards count. */
const shown = () =>
  [...document.querySelectorAll('[data-slot="toast"]')].map(
    (e) => e.textContent ?? "",
  );
const says = (text: string) => shown().some((t) => t.includes(text));

beforeEach(() => {
  vi.useFakeTimers();
  appLogWrite.mockClear();
});
afterEach(() => {
  act(() => toast.clear());
  vi.useRealTimers();
});

test("three show at most, the oldest going first", () => {
  render(<Toaster />);
  act(() => {
    for (const n of [1, 2, 3, 4]) toast.error(`Failure ${n}`);
  });
  expect(says("Failure 1")).toBe(false);
  for (const n of [2, 3, 4]) expect(says(`Failure ${n}`)).toBe(true);
});

test("an error stays, and a success leaves after 5 s", () => {
  render(<Toaster />);
  act(() => {
    toast.error("It broke");
    toast.success("Seed ready");
  });
  act(() => {
    vi.advanceTimersByTime(SHOWN_MS - 100);
  });
  expect(says("Seed ready")).toBe(true);
  act(() => {
    vi.advanceTimersByTime(200);
  });
  expect(says("Seed ready")).toBe(false);
  act(() => {
    vi.advanceTimersByTime(60_000);
  });
  expect(says("It broke")).toBe(true);
});

test("a toast writes its line to the app log", () => {
  toast.success("Seed ready");
  expect(appLogWrite).toHaveBeenCalledWith("info", "Seed ready", null);
});

test("a progress toast shows its step and is replaced by its result", () => {
  render(<Toaster />);
  act(() => {
    toast.progress({
      id: "g",
      text: "Generating",
      step: "Placing items (3/7)",
      fraction: 3 / 7,
    });
  });
  expect(says("Placing items (3/7)")).toBe(true);
  expect(
    document
      .querySelector('[data-slot="toast"] [role="progressbar"]')
      ?.getAttribute("aria-valuenow"),
  ).toBe("43");
  act(() => {
    toast.success("Seed ready", { id: "g" });
  });
  expect(says("Placing items (3/7)")).toBe(false);
  expect(says("Seed ready")).toBe(true);
});

test("an error toast's Report a bug opens the dialog with its words", () => {
  useReport.setState({ open: false, note: "" });
  render(<Toaster />);
  act(() => {
    toast.error("It broke");
  });
  const button = [
    ...document.querySelectorAll('[data-slot="toast"] button'),
  ].find((b) => b.textContent === "Report a bug");
  act(() => (button as HTMLElement).click());
  expect(useReport.getState()).toEqual({
    open: true,
    note: "",
    known: "It broke",
    kind: "bug",
  });
  expect(says("It broke")).toBe(false);
});
