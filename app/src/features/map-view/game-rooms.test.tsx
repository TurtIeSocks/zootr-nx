import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { OFF } from "@/features/map-view/dev-view";
import { keep } from "@/features/map-view/fixture";
import { GameRoomMarks } from "@/features/map-view/game-room-marks";
import { GameRooms } from "@/features/map-view/game-rooms";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", () => ({
  commands: {
    mapGameRooms: () =>
      Promise.resolve({
        status: "ok",
        data: {
          "1F": [
            {
              room: 3,
              name: "Fake Hall",
              outline: [
                [
                  [0, 0],
                  [0, 10],
                  [10, 10],
                  [10, 0],
                ],
              ],
              label: [5, 5],
            },
            { room: 4, name: null, outline: [], label: [20, 5] },
          ],
        },
      }),
    mapGameLinks: () =>
      Promise.resolve({
        status: "ok",
        data: [
          {
            from: 3,
            to: 4,
            via: "door",
            floor: "1F",
            at: [12, 5],
            lands: "1F",
            land: [12, 5],
            up: false,
            gate: null,
          },
          {
            from: 3,
            to: 9,
            via: "drop",
            floor: "1F",
            at: [2, 2],
            lands: "B1",
            land: [2, 2],
            up: false,
            gate: 0,
          },
          {
            from: 9,
            to: 3,
            via: "climb",
            floor: "B1",
            at: [2, 2],
            lands: "1F",
            land: [3, 3],
            up: true,
            gate: 1,
          },
        ],
      }),
  },
}));

afterEach(() => {
  cleanup();
  useUi.setState({ mapGameRooms: false, mapDevGameRooms: true });
  useChecks.setState({ picked: null });
});

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };
const onLevel = vi.fn();

/** The layer's two halves, without the zones drawn between them. */
const layer = () => (
  <>
    <GameRooms area={keep()} level={level} r={1} />
    <GameRoomMarks area={keep()} level={level} r={1} onLevel={onLevel} />
  </>
);

test("the layer draws each room of the floor, named, while its box is on", async () => {
  const { rerender } = render(
    <svg role="img" aria-label="map">
      {layer()}
    </svg>,
  );
  expect(document.querySelector("[data-game-rooms]")).toBeNull();

  useUi.setState({ mapGameRooms: true });
  rerender(
    <svg role="img" aria-label="map">
      {layer()}
    </svg>,
  );
  expect(await screen.findByText("3 Fake Hall")).toBeTruthy();
  expect(screen.getByText("4")).toBeTruthy();
  const outline = document.querySelector("[data-game-rooms] path");
  expect(outline?.getAttribute("d")).toBe("M0 0L0 10L10 10L10 0Z");
});

test("the layer draws a dot where each link crosses, a pit's lettered and opening the floor below", async () => {
  useUi.setState({ mapGameRooms: true });
  render(
    <svg role="img" aria-label="map">
      {layer()}
    </svg>,
  );
  expect(
    await screen.findByRole("button", { name: "Rooms 3 and 4" }),
  ).toBeTruthy();
  const pit = screen.getByRole("button", { name: "A: Down to B1" });
  expect(pit.getAttribute("data-via")).toBe("drop");
  expect(pit.querySelector("[data-glyph]")?.getAttribute("data-glyph")).toBe(
    "⬇️",
  );
  expect(pit.textContent).toBe("A");
  expect(screen.getByRole("button", { name: "B: Up from B1" })).toBeTruthy();
  fireEvent.click(pit);
  expect(onLevel).toHaveBeenCalledWith({ ...level, floor: "B1" });
});

test("in dev mode the layer is on from the start, and a click on a room opens the room itself", async () => {
  render(
    <PanelContext value={createPanel({ dev: { ...OFF, on: true } })}>
      <svg role="img" aria-label="map">
        {layer()}
      </svg>
    </PanelContext>,
  );
  await screen.findByText("3 Fake Hall");
  const hall = document.querySelector('[data-game-room="3"]');
  if (!hall) throw new Error("no room 3");
  fireEvent.click(hall);
  expect(useChecks.getState().picked).toBe(
    roomKey({ map: "FakeKeep", room: 3, part: "a" }),
  );
});

test("out of dev mode a room takes no clicks", async () => {
  useUi.setState({ mapGameRooms: true });
  render(
    <svg role="img" aria-label="map">
      {layer()}
    </svg>,
  );
  await screen.findByText("3 Fake Hall");
  const hall = document.querySelector('[data-game-room="3"]');
  if (!hall) throw new Error("no room 3");
  fireEvent.click(hall);
  expect(useChecks.getState().picked).toBeNull();
});
