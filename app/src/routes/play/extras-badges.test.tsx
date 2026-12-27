import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ExtrasBadges } from "@/routes/play/extras-badges";
import { summary } from "@/test/fixtures";

afterEach(cleanup);

const entry = summary({
  label: { name: "Fake seed", note: "A fake note" },
  share: "ZR1-fake",
  test: true,
  plando: true,
  release: "1.0.0",
});

test.each([
  ["Plando", "Built with a plando: items pinned to checks"],
  ["Test", "Built with a test setup: a spawn, items or new-game flags"],
  [
    "1.0.0",
    "Base game (1.0.0) support is experimental and not verified in game",
  ],
])("the %s badge takes focus and opens its tip", async (label, tip) => {
  render(<ExtrasBadges entry={entry} />);
  const badge = screen.getByText(label);
  expect(badge.tabIndex).toBe(0);
  badge.focus();
  expect((await screen.findByRole("tooltip")).textContent).toBe(tip);
});

test("the goals sit behind one flag, which a click opens in full", () => {
  render(
    <ExtrasBadges
      entry={summary({
        goals: [
          { gate: "Bridge", text: "beat:fake-boss and beat:other-boss" },
          { gate: "GanonsBossKey", text: "2 fake songs" },
        ],
      })}
    />,
  );
  expect(screen.queryByText(/fake-boss/)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "About Goals" }));
  expect(
    screen.getByText("Rainbow Bridge: beat:fake-boss and beat:other-boss"),
  ).toBeTruthy();
  expect(screen.getByText("Ganon's Boss Key: 2 fake songs")).toBeTruthy();
});

test("a seed with no goals has no flag", () => {
  render(<ExtrasBadges entry={entry} />);
  expect(screen.queryByRole("button", { name: "About Goals" })).toBeNull();
});
