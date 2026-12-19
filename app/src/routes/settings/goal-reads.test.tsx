import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { GoalCheck } from "@/bindings";
import { GoalReads } from "@/routes/settings/goal-reads";

const checks: Record<string, GoalCheck> = {
  "4 of medallions": {
    kind: "Reads",
    reads: "Any 4 of the 6 medallions",
    size: 60,
    most: 4096,
  },
  "4 of songs": {
    kind: "Reads",
    reads: "Any 4 of the 12 songs",
    size: 3000,
    most: 4096,
  },
  "item:nope": { kind: "Refused", error: "unknown word `item:nope`" },
};

vi.mock("@/bindings", () => ({
  commands: {
    goalCheck: (text: string) => Promise.resolve(checks[text]),
  },
}));

afterEach(cleanup);

test("a goal reads in plain words, its size shown only near the most", async () => {
  render(<GoalReads text="4 of medallions" />);
  expect(
    await screen.findByText("Reads as: Any 4 of the 6 medallions"),
  ).toBeTruthy();
  expect(screen.queryByText(/words\)/)).toBeNull();

  cleanup();
  render(<GoalReads text="4 of songs" />);
  expect(await screen.findByText("(3000 of 4096 words)")).toBeTruthy();
});

test("a goal that can't be one says why, and a blank one says nothing", async () => {
  const { rerender } = render(<GoalReads text="item:nope" />);
  expect(await screen.findByText("unknown word `item:nope`")).toBeTruthy();

  rerender(<GoalReads text="  " />);
  expect(screen.queryByText(/unknown word/)).toBeNull();
});
