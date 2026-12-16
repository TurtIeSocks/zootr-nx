import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { keep } from "@/features/map-view/fixture";
import { GameRooms } from "@/features/map-view/game-rooms";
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
        data: {
          "1F": [
            { from: 3, to: 4, via: "door", at: [12, 5] },
            { from: 3, to: 9, via: "drop", at: [2, 2] },
          ],
          B1: [{ from: 9, to: 3, via: "climb", at: [2, 2] }],
        },
      }),
  },
}));

afterEach(() => {
  cleanup();
  useUi.setState({ mapGameRooms: false });
});

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

test("the layer draws each room of the floor, named, while its box is on", async () => {
  const { rerender } = render(
    <svg role="img" aria-label="map">
      <GameRooms area={keep()} level={level} r={1} />
    </svg>,
  );
  expect(document.querySelector("[data-game-rooms]")).toBeNull();

  useUi.setState({ mapGameRooms: true });
  rerender(
    <svg role="img" aria-label="map">
      <GameRooms area={keep()} level={level} r={1} />
    </svg>,
  );
  expect(await screen.findByText("3 Fake Hall")).toBeTruthy();
  expect(screen.getByText("4")).toBeTruthy();
  const outline = document.querySelector("[data-game-rooms] path");
  expect(outline?.getAttribute("d")).toBe("M0 0L0 10L10 10L10 0Z");
});

test("the layer draws the floor's links between its rooms, a way down to another floor by the room's number", async () => {
  useUi.setState({ mapGameRooms: true });
  render(
    <svg role="img" aria-label="map">
      <GameRooms area={keep()} level={level} r={1} />
    </svg>,
  );
  expect(await screen.findByText("↓ 9")).toBeTruthy();
  const door = document.querySelector("[data-game-links] [data-via=door]");
  expect(door?.querySelector("title")?.textContent).toBe("3 to 4: door");
  expect(document.querySelector("[data-via=climb]")).toBeNull();
});
