import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Nearby } from "@/bindings";
import { CheckList } from "@/routes/checks/check-list";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

const asked = vi.fn<() => Nearby>();
let playing = true;

vi.mock("@/bindings", async (original) => {
  const real = await original<typeof import("@/bindings")>();
  return {
    ...real,
    commands: {
      ...real.commands,
      checksNearby: () => Promise.resolve({ status: "ok", data: asked() }),
    },
  };
});

vi.mock("@/stores/tracked", async (original) => ({
  ...(await original<typeof import("@/stores/tracked")>()),
  usePlayingNow: () => playing,
  trackedRun: () => "fake-run",
}));

/** Link at `x` on Fake Hill, the lake's chest `lake` m off and the
 * woods' 50. */
const answer = (x: number, lake: number): Nearby => ({
  map: "FakeHill",
  at: [x, 0, 0],
  checks: {
    "1": { metres: 50, doors: 1 },
    "2": { metres: lake, doors: 0 },
  },
});

beforeEach(() => {
  vi.useFakeTimers();
  playing = true;
  useUi.setPath("checks.sort", "near");
  useChecks.setState({
    rows: [
      row("1", "Fake Woods", "Woods chest"),
      row("2", "Fake Lake", "Lake chest"),
    ],
    doors: [],
    loaded: true,
    id: 7,
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  asked.mockReset();
  useUi.setPath("checks.sort", "area");
});

/** The areas' headings, top to bottom. */
const order = () =>
  screen.getAllByRole("button", { name: /^Fake / }).map((b) => b.textContent);

/** Lets a second of polling pass. */
const tick = () => act(() => vi.advanceTimersByTimeAsync(1000));

test("Nearest puts the nearest area first, each row saying how far", async () => {
  asked.mockReturnValue(answer(0, 12));
  render(<CheckList />, virtual);
  await act(() => vi.advanceTimersByTimeAsync(0));
  expect(order()).toEqual(["Fake Lake", "Fake Woods"]);
  expect(screen.getByText("12 m")).toBeTruthy();
  expect(screen.getByText("1 door")).toBeTruthy();
});

test("a new order waits while the pointer is on the list", async () => {
  asked.mockReturnValue(answer(0, 12));
  const { container } = render(<CheckList />, virtual);
  await act(() => vi.advanceTimersByTimeAsync(0));
  const list = container.firstElementChild as HTMLElement;
  fireEvent.pointerEnter(list);
  // Link walks off, and the lake is now the far one.
  asked.mockReturnValue(answer(20, 90));
  await tick();
  expect(order()).toEqual(["Fake Lake", "Fake Woods"]);
  fireEvent.pointerLeave(list);
  await tick();
  expect(order()).toEqual(["Fake Woods", "Fake Lake"]);
});

test("a step under 8 m keeps the order", async () => {
  asked.mockReturnValue(answer(0, 12));
  render(<CheckList />, virtual);
  await act(() => vi.advanceTimersByTimeAsync(0));
  asked.mockReturnValue(answer(3, 90));
  await tick();
  expect(order()).toEqual(["Fake Lake", "Fake Woods"]);
});

test("with no game the list goes by area and nothing is asked", async () => {
  playing = false;
  render(<CheckList />, virtual);
  await tick();
  expect(asked).not.toHaveBeenCalled();
  expect(order()).toEqual(["Fake Lake", "Fake Woods"]);
  expect(screen.queryByText(/ m$/)).toBeNull();
});
