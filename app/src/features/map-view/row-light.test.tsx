import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type RoomOutlines } from "@/bindings";
import type { DevView } from "@/features/map-view/dev-view";
import { keep, pin, state } from "@/features/map-view/fixture";
import { dim, light } from "@/features/map-view/lit";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { RowLight } from "@/features/map-view/row-light";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const OUTLINES: RoomOutlines = {
  shapes: ["1F", "2F"].map((floor, i) => ({
    room: 2,
    part: "b",
    floor,
    rings: [
      [
        [i, 0],
        [4, 0],
        [4, 4],
      ],
    ],
    label: [2, 0, 1],
    drawn: true,
  })),
  doors: [],
  switches: [{ hash: 77, at: [6, 0, 7], floor: "1F" }],
  exits: [
    { hash: 5, at: [8, 0, 9], floor: "1F" },
    { hash: 5, at: [10, 0, 9], floor: "1F" },
    { hash: 6, at: [1, 9, 1], floor: "2F" },
  ],
  landmarks: [],
};

test("what a row names lights on the floor shown: a part's floor, a check, a switch, each of an exit's triggers", async () => {
  vi.spyOn(commands, "devMapOutlines").mockResolvedValue({
    status: "ok",
    data: OUTLINES,
  });
  const dev: DevView = {
    on: true,
    undealt: new Set(),
    pinned: new Set(),
    logic: { disk: true, error: null, rules: {}, version: 300 },
    reload: vi.fn(),
  };
  const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };
  const map = state({
    areas: [keep()],
    pins: [pin("1", "FakeKeep", 3, 4, "1F")],
  });
  const store = createPanel({ dev, state: map, level });
  const { container } = render(
    <PanelContext value={store}>
      <svg>
        <title>map</title>
        <RowLight
          state={map}
          area={keep()}
          level={level}
          frame={[0, 0, 50, 36]}
          r={1}
        />
      </svg>
    </PanelContext>,
  );
  const spots = () =>
    [...container.querySelectorAll("circle")].map((c) => [
      c.getAttribute("cx"),
      c.getAttribute("cy"),
    ]);
  expect(container.querySelector("[data-lit]")).toBeNull();
  act(() => light(store, "part:2:b"));
  await waitFor(() =>
    expect(container.querySelectorAll("path")).toHaveLength(1),
  );
  act(() => light(store, "check:1"));
  expect(spots()).toEqual([["3", "4"]]);
  act(() => light(store, "switch:77"));
  await waitFor(() => expect(spots()).toEqual([["6", "7"]]));
  act(() => light(store, "exit:5"));
  expect(spots()).toEqual([
    ["8", "9"],
    ["10", "9"],
  ]);
  act(() => light(store, "exit:6"));
  expect(spots()).toEqual([]);
  // A row left late doesn't put out the next one's.
  act(() => dim(store, "exit:5"));
  expect(store.getState().lit).toBe("exit:6");
});
