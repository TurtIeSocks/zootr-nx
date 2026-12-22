import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { useDev } from "@/stores/dev";
import { useMeasure } from "@/stores/measure";
import { err, game, measureStart, measureStop } from "@/test/dev-game";
import { fakeGame, openTab, renderReady } from "@/test/dev-window";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();
beforeEach(() =>
  useMeasure.setState({ age: null, error: undefined, live: null }),
);

/** The window on Measure, the game read. */
async function onMeasure() {
  await renderReady();
  await openTab("Measure");
  await screen.findByRole("region", { name: "Abilities" });
}

/** Presses the big button by its label. */
const press = async (name: string) =>
  act(async () => {
    fireEvent.click(await screen.findByRole("button", { name }));
  });

/** Link walks to `at` of `map`. */
const walk = (map: string, ...at: number[]) =>
  act(() => useDev.setPath("here", { map, at }));

/** What the panel reads for one distance. */
const reading = (label: string) =>
  within(screen.getByRole("region", { name: "Distance" })).getByText(label)
    .nextElementSibling?.textContent;

/** An ability's row, as text. */
const row = (name: string) =>
  screen.getByText(name).closest("li")?.textContent ?? "";

test("Start runs the distance live, Stop holds it, and Clear drops it", async () => {
  await onMeasure();
  await press("Start");
  walk("FakeHill_Child", 3, 4, 0);
  expect(reading("Flat")).toBe("3.00 m");
  expect(reading("Up or down")).toBe("4.00 m up");
  expect(reading("Straight")).toBe("5.00 m");

  await press("Stop");
  walk("FakeHill_Child", 9, 9, 9);
  expect(reading("Flat")).toBe("3.50 m");
  expect(screen.getByRole("button", { name: "Start" })).toBeTruthy();

  await press("Clear");
  expect(screen.queryByText("Flat")).toBeNull();
});

test("a refused press says why and keeps the measurement running", async () => {
  await onMeasure();
  measureStart.mockImplementationOnce(() => err("The game is loading"));
  await press("Start");
  expect(screen.getByRole("alert").textContent).toBe("The game is loading");

  await press("Start");
  expect(screen.queryByRole("alert")).toBeNull();
  measureStop.mockImplementationOnce(() => err("Link is in FakeTemple"));
  await press("Stop");
  expect(screen.getByRole("alert").textContent).toBe("Link is in FakeTemple");
  expect(screen.getByRole("button", { name: "Stop" })).toBeTruthy();
});

test("the distance is unknown while Link is on another map or the game is gone", async () => {
  await onMeasure();
  await press("Start");
  walk("FakeHill_Child", 1, 0, 0);
  expect(reading("Flat")).toBe("1.00 m");

  act(() => useDev.setPath("game.state.map", "FakeTemple"));
  walk("FakeTemple", 2, 0, 0);
  expect(reading("Flat")).toBe("Unknown");

  game.state = undefined;
  act(() => useDev.setState({ game: { error: "gone" }, browsing: true }));
  expect(reading("Flat")).toBe("Unknown");
  const stop = screen.getByRole("button", { name: "Stop" });
  expect(stop.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(stop);
  expect(measureStop).not.toHaveBeenCalled();
});

test("each ability says what it makes of the distance, at Link's age or the one picked", async () => {
  await onMeasure();
  expect(row("Jump")).toBe("Jump4.00 m flat, logic counts 3.00 m");
  await press("Start");
  await press("Stop");
  // 3.5 m: past what logic counts for a child, well within an adult's.
  expect(row("Jump")).toContain("Close");
  expect(row("Hookshot")).toBe("Hookshotabout 10.00 m straightReaches");
  expect(row("Jump off an edge")).toBe("Jump off an edgeNot measured");
  expect(row("Dive")).toBe("Dive3.00 m in water");

  fireEvent.click(
    within(screen.getByRole("region", { name: "Abilities" })).getByRole(
      "button",
      { name: "Adult" },
    ),
  );
  expect(row("Jump")).toContain("Reaches");
});
