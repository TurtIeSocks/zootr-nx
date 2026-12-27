import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AfterPicker } from "@/features/map-view/after-picker";
import { state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

const three = vi.hoisted(() => ({ on: true }));

vi.mock("@/features/map-view/use-three", () => ({ useThree: () => three.on }));

beforeEach(() => {
  three.on = true;
});

afterEach(() => {
  cleanup();
  useShell.setPath("pages", undefined);
});

const FIELD = state({ thaws: { FakeField: false } });

const level = (area: string, age: 0 | 1): Level => ({ area, age, floor: null });

/** The picker on `at`, the adult's field unless told, beside a game that has
 * it `after`, or none. */
function show(after?: boolean, at = level("FakeField", 1)) {
  const panel = createPanel({ after });
  render(
    <PanelContext value={panel}>
      <AfterPicker state={FIELD} level={at} />
    </PanelContext>,
  );
  return panel;
}

const picked = () =>
  screen
    .getAllByRole("button", { pressed: true })
    .map((b) => b.textContent || b.getAttribute("aria-label"));
const pick = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

test("with no game it starts before the Water Temple, and has no mark", () => {
  show();
  expect(picked()).toEqual(["Before"]);
  pick("After");
  expect(picked()).toEqual(["After"]);
  expect(screen.queryByRole("button", { name: "Follow the game" })).toBeNull();
});

test("it's as the game has it until a hand pick, and the mark follows again", () => {
  const panel = show(true);
  expect(picked()).toEqual(["Follow the game", "After"]);
  pick("Before");
  expect(picked()).toEqual(["Before"]);
  pick("Follow the game");
  expect(picked()).toEqual(["Follow the game", "After"]);

  // Let go, it keeps what it showed as the game moves.
  pick("Follow the game");
  act(() => panel.setState({ after: false }));
  expect(picked()).toEqual(["After"]);
});

test("only the adult's areas that thaw have it, and only in 3D", () => {
  show(undefined, level("FakeField", 0));
  show(undefined, level("FakeKeep", 1));
  three.on = false;
  show();
  expect(screen.queryByRole("button")).toBeNull();
});
