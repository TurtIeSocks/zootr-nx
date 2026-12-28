import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { atWork } from "@/features/map-view/at-work";
import { WorkChip } from "@/features/map-view/work-chip";
import { useShell } from "@/stores/shell";

beforeEach(() => {
  vi.useFakeTimers();
  useShell.setState({ pages: undefined });
});
afterEach(() => vi.useRealTimers());

/** Work that goes on until it's let through. */
function gate() {
  let resolve = () => {};
  const promise = new Promise<void>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

const said = () => screen.queryByRole("status")?.textContent ?? null;
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

it("says what's being done and for how long, the oldest first", async () => {
  const [save, read] = [gate(), gate()];
  render(<WorkChip />);
  let saving = Promise.resolve();
  act(() => {
    saving = atWork("Saving 3 zones", () => save.promise);
  });
  expect(said()).toBeNull();
  await pass(2100);
  expect(said()).toBe("Saving 3 zones…2 s");

  act(() => void atWork("Reading the zones", () => read.promise));
  await pass(1000);
  expect(said()).toBe("Saving 3 zones…3 s");

  save.resolve();
  await act(() => saving);
  expect(said()).toBe("Reading the zones…1 s");
  read.resolve();
  await pass(0);
  expect(said()).toBeNull();
});

it("goes away when the work fails, which its caller still hears of", async () => {
  render(<WorkChip />);
  const failed = atWork("Saving", () => Promise.reject(new Error("fake")));
  await expect(failed).rejects.toThrow("fake");
  await pass(1000);
  expect(said()).toBeNull();
});
