import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { floor, mapShown, state } from "@/features/map-view/fixture";
import { groundKey } from "@/features/map-view/ground";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { pickAfter } from "@/features/map-view/use-after";
import { useMapShown } from "@/features/map-view/use-map-shown";
import { pickByHand } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

afterEach(() => {
  cleanup();
  useShell.setPath("pages", undefined);
});

const way = (water: number | null, chosen: number | null) => ({
  water,
  state: chosen,
  layers: [],
});

/** The keep: a B1 at two water levels, and a 1F at both in two states. */
const KEEP = state({
  thaws: { FakeField: true },
  refilled: true,
  floors: {
    FakeKeep: [
      { ...floor("B1", []), variants: [way(1, null), way(2, null)] },
      {
        ...floor("1F", []),
        variants: [way(1, 0), way(1, 1), way(2, 0), way(2, 1)],
      },
    ],
  },
});

const at = (level: Level, panel = createPanel()) =>
  renderHook(() => useMapShown(KEEP, level), {
    wrapper: ({ children }) => (
      <PanelContext value={panel}>{children}</PanelContext>
    ),
  }).result;

test("a dungeon has one water level, and each floor a state of its own", () => {
  const shown = at({ area: "FakeKeep", age: 0, floor: "B1" });
  const first = { water: 1, states: { "1F": 0 }, refilled: true };
  expect(shown.current).toEqual(mapShown(first));
  // Picked on one floor, shown on whichever is.
  act(() => pickByHand(KEEP, "FakeKeep", "1F", 2, 1));
  expect(shown.current).toEqual(
    mapShown({ water: 2, states: { "1F": 1 }, refilled: true }),
  );
});

test("a map read again that shows the same keeps it", () => {
  const level: Level = { area: "FakeKeep", age: 0, floor: "1F" };
  const { result, rerender } = renderHook(
    ({ map }) => useMapShown(map, level),
    {
      initialProps: { map: KEEP },
      wrapper: ({ children }) => (
        <PanelContext value={createPanel()}>{children}</PanelContext>
      ),
    },
  );
  const first = result.current;
  rerender({ map: structuredClone(KEEP) });
  expect(result.current).toBe(first);
});

test("it follows the game as the pictures do", () => {
  const drawn = { water: 2, state: 1 };
  const panel = createPanel({
    following: {
      FakeKeep: { B1: { water: 2, state: null }, "1F": drawn },
    },
  });
  const shown = at({ area: "FakeKeep", age: 1, floor: "1F" }, panel);
  expect(shown.current).toMatchObject({ water: 2, states: { "1F": 1 } });
  act(() => pickByHand(KEEP, "FakeKeep", "1F", 1, 0));
  expect(shown.current).toMatchObject({ water: 1, states: { "1F": 0 } });
});

test("the floor looked at counts where it has a state", () => {
  const on = (floor: string) => at({ area: "FakeKeep", age: 0, floor });
  expect(on("1F").current.at).toBe("1F");
  expect(on("B1").current.at).toBeNull();
});

test("after the Water Temple an area with another map has other ground", () => {
  const field: Level = { area: "FakeField", age: 1, floor: null };
  const shown = at(field);
  const key = (area: string) => groundKey(KEEP, area, shown.current);
  expect(key("FakeField")).toBe("1FakeField");
  act(() => pickAfter(KEEP, true));
  expect(shown.current.after).toBe(true);
  expect([key("FakeField"), key("FakeKeep")]).toEqual([
    "2FakeField",
    "1FakeKeep",
  ]);
  // A child's never thaws.
  expect(at({ ...field, age: 0 }).current.after).toBe(false);
});
