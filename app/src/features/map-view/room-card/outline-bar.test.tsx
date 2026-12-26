import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type DevRoom } from "@/bindings";
import { closeCard } from "@/features/map-view/dev-picks";
import {
  addCorner,
  closeRing,
  startOutline,
} from "@/features/map-view/outline-draft";
import { roomKey } from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import {
  card,
  HALL,
  MAP,
  mock,
  ok,
  panel,
  ROOMS,
  shown,
  unfolded,
} from "@/test/room-card";

beforeEach(unfolded);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
  useShell.setPath("pages.outline", undefined);
  useShell.setPath("pages.cardFolds", undefined);
});

const outline = () => useShell.getState().pages?.outline;
const picked = () => useChecks.getState().picked;

/** Draws a square ring from the map's side and closes it. */
const square = () =>
  act(() => {
    addCorner([0, 0]);
    addCorner([4, 0]);
    addCorner([4, 4]);
    closeRing();
  });

/** `checks` moved by an outline's save, and nothing else. */
const moved = (checks: number) => ({ checks, switches: 0, exits: 0 });

test("a new zone's outline is named at its save, which adds it and sorts its room", async () => {
  mock();
  const add = vi
    .spyOn(commands, "devAddZone")
    .mockImplementation(() => ok("c"));
  const sort = vi
    .spyOn(commands, "devOutlineZone")
    .mockImplementation(() =>
      ok({ joined: moved(1), left: moved(0), unplaced: [], version: 11 }),
    );
  card(panel(10));
  fireEvent.click(await screen.findByRole("button", { name: "Draw a zone" }));
  expect(outline()).toMatchObject({ zone: null, floor: "1F", rings: [] });
  await screen.findByText(/Click the map for each corner/);
  square();
  const name = await screen.findByRole("textbox", {
    name: "Name of the new zone",
  });
  fireEvent.change(name, { target: { value: "Fake Shelf" } });
  const form = name.closest("form");
  if (!form) throw new Error("no form");
  await waitFor(() =>
    expect(
      within(form)
        .getByRole("button", { name: "Save" })
        .hasAttribute("disabled"),
    ).toBe(false),
  );
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(useChecks.getState().picked).toBe(
      roomKey({ map: MAP, room: 2, part: "c" }),
    ),
  );
  expect(add).toHaveBeenCalledWith(HALL, "Fake Shelf", [10, 2, 30]);
  const ring = [
    [0, 0],
    [4, 0],
    [4, 4],
  ];
  expect(sort).toHaveBeenCalledWith(MAP, HALL, "c", [ring], "1F");
  expect(outline()).toMatchObject({ zone: "c", sorted: { joined: moved(1) } });
});

test("a zone's outline saves on it, says what moved, and goes with the card", async () => {
  mock();
  const sort = vi.spyOn(commands, "devOutlineZone").mockImplementation(() =>
    ok({
      joined: moved(2),
      left: moved(1),
      unplaced: ["Fake gate"],
      version: 12,
    }),
  );
  const view = card(panel(11));
  fireEvent.click(
    await screen.findByRole("button", { name: "Outline Fake Ledge" }),
  );
  expect(outline()).toMatchObject({ zone: "b", closed: false });
  // Its save is on the zone's own card, which opens.
  expect(picked()).toMatch(/#2:b$/);
  view.rerender(shown(panel(11), "b"));
  square();
  fireEvent.click(
    await screen.findByRole("button", { name: "Save the outline" }),
  );
  await screen.findByText(
    "1 check went back to the room, 2 checks joined the zone.",
  );
  screen.getByText("No position, left where they were: Fake gate");
  expect(sort).toHaveBeenCalledWith(
    MAP,
    HALL,
    "b",
    [
      [
        [0, 0],
        [4, 0],
        [4, 4],
      ],
    ],
    "1F",
  );
  act(() =>
    startOutline({ map: MAP, leaf: HALL, room: 2, zone: "b", floor: "1F" }),
  );
  act(closeCard);
  view.unmount();
  expect(outline()).toBeUndefined();
});

test("a zone's saved outline opens closed, its corners to drag", async () => {
  mock({
    ...ROOMS,
    rooms: ROOMS.rooms.map((r) =>
      r.part === "b"
        ? {
            ...r,
            floor: "1F",
            label: [2.5, 1.5] as [number, number],
            outline: [
              [
                [1, 1],
                [3, 1],
                [3, 3],
              ],
            ] as DevRoom["outline"],
          }
        : r,
    ),
  });
  card(panel(12), "b");
  fireEvent.click(
    await screen.findByRole("button", { name: "Edit the outline" }),
  );
  expect(outline()).toMatchObject({ zone: "b", closed: true });
  expect(outline()?.rings[0]).toHaveLength(3);
  fireEvent.click(screen.getByRole("button", { name: "To Fake Hall" }));
  expect(picked()).toMatch(/#2:a$/);
});
