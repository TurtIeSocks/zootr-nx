import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { StepEvent } from "@/bindings";
import { GenerateSteps } from "@/features/generate/generate-steps";
import { stepped, useSeeds } from "@/stores/seeds";

/** How often a step line drew: its spinner is its own, and nothing else
 * draws it. */
const draws = vi.hoisted(() => ({ lines: 0 }));
vi.mock("lucide-react", async (original) => {
  const real = await original<typeof import("lucide-react")>();
  return {
    ...real,
    Loader2: (props: Parameters<typeof real.Loader2>[0]) => {
      draws.lines++;
      return <real.Loader2 {...props} />;
    },
  };
});

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  useSeeds.setPath("steps", null);
  useSeeds.setPath("generating", false);
});

test("a running step's clock ticking draws its time, not the step's line", async () => {
  const events: StepEvent[] = [{ kind: "began", step: "dump" }];
  useSeeds.setPath(
    "steps",
    events.reduce(stepped, { rows: [], end: null, secs: 0 }),
  );
  useSeeds.setPath("generating", true);
  render(<GenerateSteps />);
  // The counter sees a draw at all.
  expect(draws.lines).toBeGreaterThan(0);
  const before = draws.lines;
  const first = screen.getByText(/^\d+\.\d s$/).textContent;
  await act(() => vi.advanceTimersByTimeAsync(2000));
  expect(screen.getByText(/^\d+\.\d s$/).textContent).not.toBe(first);
  expect(draws.lines - before).toBe(0);
});
