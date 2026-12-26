import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Area, DevRooms } from "@/bindings";
import { field, state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { partPick } from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import {
  card,
  HALL,
  mock,
  panel,
  part,
  ROOMS,
  unfolded,
} from "@/test/room-card";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
  useShell.setPath("pages.cardFolds", undefined);
});

const RING = [
  [
    [1, 1],
    [3, 1],
    [3, 3],
  ],
] as DevRooms["rooms"][number]["outline"];

/** The hall with a part of each kind: a drawn zone, a grotto and a piece
 * of derive's. */
const MIXED: DevRooms = {
  ...ROOMS,
  rooms: [
    ...ROOMS.rooms.filter((r) => r.part !== "b"),
    part(2, "b", HALL, { part_name: "Fake Ledge", outline: RING }),
    part(2, "c", HALL, { part_name: "Fake grotto", stays: true }),
    part(2, "d", HALL),
  ],
};

const fold = (name: RegExp) => screen.findByRole("button", { name });
const names = () =>
  screen
    .getAllByRole("button", { expanded: undefined })
    .filter((b) => b.hasAttribute("aria-expanded"))
    .map((b) => b.textContent);

test("each section is a line with its count, only Your zones open, and the empty ones hidden", async () => {
  mock(MIXED);
  card(panel(200));
  await fold(/^Your zones/);
  expect(names()).toEqual([
    "Your zones1",
    "Checks in no zone1",
    "Switches1",
    "Links2",
    "Exits1",
    "Grottos and named places1",
    "Derived pieces1",
  ]);
  screen.getByRole("button", { name: "Fake Ledge" });
  expect(screen.queryByText("To the fake field")).toBeNull();
  expect(screen.queryByText("Fake grotto")).toBeNull();
});

test("a section opens on a click beside the others, and stays open on the next card", async () => {
  mock(MIXED);
  const first = card(panel(201));
  fireEvent.click(await fold(/^Exits/));
  fireEvent.click(await fold(/^Derived pieces/));
  screen.getByText("To the fake field");
  screen.getByRole("button", { name: "Piece 2d" });
  screen.getByRole("button", { name: "Fake Ledge" });
  fireEvent.click(await fold(/^Your zones/));
  first.unmount();
  card(panel(202));
  await screen.findByText("To the fake field");
  expect(screen.queryByRole("button", { name: "Fake Ledge" })).toBeNull();
});

test("a room with no zone drawn says where its checks are", async () => {
  mock({ rooms: [part(2, "a", HALL)], links: [] });
  card(panel(203));
  await screen.findByText(
    "None yet. Checks you haven't drawn a zone around sit in the room itself.",
  );
  expect(names()).toEqual(["Your zones0"]);
  // With no links there's no section to hold it.
  screen.getByRole("button", { name: "Add a link" });
});

test("a row lights what it names while the pointer's in it, and goes dark with the card", async () => {
  mock(MIXED);
  unfolded();
  const store = panel(204);
  const view = card(store);
  const at = (text: string) => {
    const row = screen.getByText(text).closest("li");
    if (!row) throw new Error(`no row ${text}`);
    return row;
  };
  await screen.findByText("Fake grotto");
  for (const [text, lit] of [
    ["Fake Ledge", "part:2:b"],
    ["Pot", "check:1"],
    ["switch:fake-gate", "switch:77"],
    ["To the fake field", "exit:5"],
  ] as const) {
    fireEvent.pointerEnter(at(text));
    expect(store.getState().lit).toBe(lit);
    fireEvent.pointerLeave(at(text));
    expect(store.getState().lit).toBeNull();
  }
  fireEvent.pointerEnter(at("To the fake field"));
  view.unmount();
  expect(store.getState().lit).toBeNull();
});

test("a place not hand-owned has its lists in the same sections", async () => {
  mock({ ...ROOMS, rooms: ROOMS.rooms.map((r) => ({ ...r, drawn: false })) });
  card(panel(205));
  await fold(/^Checks/);
  expect(names()).toEqual(["Checks1", "Links3"]);
  expect(screen.queryByText("Pot")).toBeNull();
  fireEvent.click(await fold(/^Checks/));
  screen.getByText("Pot");
});

/** The card of `key` on `area`'s map at `age`, its place one with no
 * room of its own. */
function onArea(area: Area, age: 0 | 1, key: string, version: number) {
  mock({
    rooms: [
      part(2, "a", HALL),
      part(2, "b", HALL, { part_name: "Fake Bank", outline: RING }),
    ],
    links: [],
  });
  const store = createPanel({
    dev: panel(version).getState().dev,
    state: state({ areas: [area] }),
    level: { area: area.name, age, floor: null },
  });
  const pick = partPick({ map: "FakeField_Child", room: 2, part: key });
  render(
    <PanelContext value={store}>
      <RoomCard pick={pick} onClose={() => {}} />
    </PanelContext>,
  );
}

test("an area's card is titled for the area and its age, a zone's for the zone", async () => {
  const both = field({ maps: ["FakeField_Child", "FakeField_Adult"] });
  onArea(both, 1, "a", 206);
  await screen.findByText("Fake Field (adult)");
  cleanup();
  onArea(both, 0, "b", 207);
  await screen.findByText("Fake Bank (child)");
  // One map for both ages names none.
  cleanup();
  onArea(field({ maps: ["FakeField", "FakeField"] }), 0, "a", 208);
  await screen.findByText("Fake Field");
});
