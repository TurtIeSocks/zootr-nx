import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { floor, state } from "@/features/map-view/fixture";
import { FloorPicker } from "@/features/map-view/floor-picker";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

const three = vi.hoisted(() => ({ on: false }));

vi.mock("@/features/map-view/use-three", () => ({ useThree: () => three.on }));

beforeEach(() => {
  three.on = false;
});

afterEach(() => {
  cleanup();
  useShell.setPath("pages", undefined);
});

const KEEP = state({
  floors: { FakeKeep: ["B1", "1F", "2F"].map((l) => floor(l, [])) },
});

/** The picker on the keep's 1F, then on whichever floor it picks. */
function show() {
  const at = (level: Level) => (
    <FloorPicker state={KEEP} level={level} onLevel={(l) => rerender(at(l))} />
  );
  const { rerender } = render(at({ area: "FakeKeep", age: 0, floor: "1F" }));
}

const names = () => screen.getAllByRole("button").map((b) => b.textContent);
const picked = () =>
  screen
    .getAllByRole("button")
    .filter((b) => b.getAttribute("aria-pressed") === "true")
    .map((b) => b.textContent);
const pick = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

test("the flat map picks one floor, the highest on top", () => {
  show();
  expect(names()).toEqual(["2F", "1F", "B1"]);
  pick("B1");
  expect(picked()).toEqual(["B1"]);
});

test("3D has All, until a floor is picked", () => {
  three.on = true;
  show();
  expect(names()).toEqual(["All", "2F", "1F", "B1"]);
  pick("All");
  expect(picked()).toEqual(["All"]);
  expect(useShell.getState().pages?.allFloors).toBe(true);
  pick("B1");
  expect(picked()).toEqual(["B1"]);
  expect(useShell.getState().pages?.allFloors).toBe(false);
});
