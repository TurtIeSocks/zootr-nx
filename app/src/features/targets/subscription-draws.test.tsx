import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { checkCard, dropTargetsDraft } from "@/features/targets/targets-cards";
import { TargetsPane } from "@/features/targets/targets-pane";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** How often the cards drew: a card's frame is a `Card`. */
const draws = vi.hoisted(() => ({ cards: 0 }));
vi.mock("@/components/card", async (original) => {
  const real = await original<typeof import("@/components/card")>();
  return {
    ...real,
    Card: (props: Parameters<typeof real.Card>[0]) => {
      draws.cards++;
      return <real.Card {...props} />;
    },
  };
});

vi.mock("@/bindings", () => ({
  commands: {
    exportTarget: async (name: string) => ({
      status: "ok",
      data: `preset of ${name}`,
    }),
  },
}));

beforeEach(() => {
  vi.useFakeTimers();
  Object.assign(navigator, { clipboard: { writeText: async () => {} } });
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath(
    "config",
    full({ targets: [{ name: "FakeOne", app: "/a", mod_dir: "/m" }] }),
  );
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  dropTargetsDraft();
});

test("the moment a card's Copy says Copied draws the button, not the card", async () => {
  render(<TargetsPane />);
  // The counter sees a draw at all.
  expect(draws.cards).toBeGreaterThan(0);
  const copy = screen.getByRole("button", { name: "Copy FakeOne" });
  await act(async () => {
    fireEvent.click(copy);
  });
  const before = draws.cards;
  // The moment passes, and the button goes back to its icon.
  await act(() => vi.advanceTimersByTimeAsync(2000));
  expect(draws.cards - before).toBe(0);
});

test("what Check found draws the findings, not the card", () => {
  render(<TargetsPane />);
  const field = document.querySelector<HTMLElement>('[id$="-name"]');
  const cardKey = field?.id.replace(/-name$/, "") ?? "";
  const before = draws.cards;
  act(() => checkCard(cardKey, [{ mark: "pass", text: "App found" }]));
  expect(screen.getByText("App found")).toBeTruthy();
  expect(draws.cards - before).toBe(0);
});
