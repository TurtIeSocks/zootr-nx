import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type MapPart } from "@/bindings";
import type { DevView } from "@/features/map-view/dev-view";
import { keep } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { RoomWarps } from "@/features/map-view/room-warps";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** The keep whole, by its door's arrival, and its rooms 2, 3 and 5:
 * room 5 has an arrival of its own, room 2 only doors, room 3 neither. */
const PARTS: MapPart[] = [
  {
    area: "FakeKeep",
    map: "FakeKeep",
    room: 3,
    label: "03 Fake Well",
    landings: [
      {
        place: "FakeKeep/FakeDoor",
        beside: "91",
        spot: "auto",
        label: "beside FakeTorch",
      },
      {
        place: "FakeKeep/FakeDoor",
        beside: "92",
        spot: "auto",
        label: "beside FakeChest",
      },
    ],
  },
  {
    area: "FakeKeep",
    map: "FakeKeep",
    room: 5,
    label: "05 Fake Vault",
    landings: [
      {
        place: "FakeKeep/FakeVault",
        beside: null,
        spot: "auto",
        label: "FakeVault",
      },
    ],
  },
  {
    area: "FakeKeep",
    map: "FakeKeep",
    room: 2,
    label: "02 Fake Hall",
    landings: [
      {
        place: "FakeKeep/FakeDoor",
        beside: "77",
        spot: "back",
        label: "door to room 1",
      },
      {
        place: "FakeKeep/FakeVault",
        beside: "78",
        spot: "front",
        label: "door to room 5",
      },
    ],
  },
  {
    area: "FakeKeep",
    map: "FakeKeep",
    room: null,
    label: "Whole dungeon",
    landings: [
      {
        place: "FakeKeep/FakeDoor",
        beside: null,
        spot: "auto",
        label: "FakeDoor",
      },
    ],
  },
];

const view = (parts?: MapPart[]): DevView => ({
  on: true,
  undealt: new Set(),
  pinned: new Set(),
  parts,
  warping: {
    busy: false,
    said: undefined,
    error: undefined,
    run: async (req) => void (await req()),
    clear: () => {},
  },
});

const rooms = (parts?: MapPart[]) =>
  render(
    <PanelContext value={createPanel({ dev: view(parts) })}>
      <RoomWarps area={keep()} age={0} />
    </PanelContext>,
  );

test("a dungeon's room list leads with the whole map, then its rooms by number", async () => {
  rooms(PARTS);
  fireEvent.pointerDown(
    screen.getByRole("button", { name: "Warp to a room of Fake Keep" }),
    { button: 0, ctrlKey: false },
  );
  const menu = await screen.findByRole("menu");
  expect(
    within(menu)
      .getAllByRole("menuitem")
      .map((i) => i.textContent),
  ).toEqual([
    "Warp hereFakeDoor",
    "02 Fake Hall",
    "03 Fake Well",
    "05 Fake Vault",
  ]);
});

test("a room with no arrival warps beside its door nearest its middle, or another", async () => {
  const warp = vi
    .spyOn(commands, "devWarpPart")
    .mockResolvedValue({ status: "ok", data: "sent" });
  rooms(PARTS);
  fireEvent.pointerDown(
    screen.getByRole("button", { name: "Warp to a room of Fake Keep" }),
    { button: 0, ctrlKey: false },
  );
  const menu = await screen.findByRole("menu");
  fireEvent.keyDown(
    within(menu).getByRole("menuitem", { name: "02 Fake Hall" }),
    {
      key: "ArrowRight",
    },
  );
  const hall = (await screen.findAllByRole("menu")).at(-1);
  if (!hall) throw new Error("no room menu");
  expect(within(hall).getByText("Other doors")).toBeTruthy();
  fireEvent.click(within(hall).getByRole("menuitem", { name: /Warp here/ }));
  await waitFor(() =>
    expect(warp).toHaveBeenCalledWith("FakeKeep/FakeDoor", "77", "back"),
  );
});

test("a room with no arrival and no door warps beside its own placement", async () => {
  const warp = vi
    .spyOn(commands, "devWarpPart")
    .mockResolvedValue({ status: "ok", data: "sent" });
  rooms(PARTS);
  fireEvent.pointerDown(
    screen.getByRole("button", { name: "Warp to a room of Fake Keep" }),
    { button: 0, ctrlKey: false },
  );
  const menu = await screen.findByRole("menu");
  fireEvent.keyDown(
    within(menu).getByRole("menuitem", { name: "03 Fake Well" }),
    { key: "ArrowRight" },
  );
  const well = (await screen.findAllByRole("menu")).at(-1);
  if (!well) throw new Error("no room menu");
  expect(within(well).getByText("Other placements")).toBeTruthy();
  fireEvent.click(within(well).getByRole("menuitem", { name: /Warp here/ }));
  await waitFor(() =>
    expect(warp).toHaveBeenCalledWith("FakeKeep/FakeDoor", "91", "auto"),
  );
});

test("a dungeon with no part to land in lists no rooms", () => {
  rooms([]);
  expect(
    screen.queryByRole("button", { name: "Warp to a room of Fake Keep" }),
  ).toBeNull();
  rooms(undefined);
  expect(
    screen.queryByRole("button", { name: "Warp to a room of Fake Keep" }),
  ).toBeNull();
});
