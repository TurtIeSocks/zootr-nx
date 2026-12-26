import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { DevRoom, FloorZone } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { FloorZones } from "@/features/map-view/floor-zones";
import { startOutline } from "@/features/map-view/outline-draft";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { partPick, roomKey } from "@/features/map-view/rooms-data";
import { zoneSaid } from "@/features/map-view/zone-surface";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

const square: FloorZone["rings"] = [
  [
    [0, 0],
    [0, 10],
    [10, 10],
    [10, 0],
  ],
];

const zone = (over: Partial<FloorZone>): FloorZone => ({
  room: 3,
  name: "Fake Hall",
  surface: "ground",
  area: 100,
  heights: [0, 1],
  floor: "1F",
  rings: square,
  small: false,
  ...over,
});

const ZONES = [
  zone({}),
  zone({ surface: "poison water", area: 0.4, small: true }),
  zone({ surface: "lava", floor: "B1" }),
  zone({ surface: "ice", room: 4 }),
  zone({ surface: "sand", room: null }),
];

const part = (room: number, key: string): DevRoom => ({
  room,
  part: key,
  leaf: `dungeons/fake-keep/room-0${room}`,
  name: "Fake Hall",
  part_name: null,
  checks: [],
  keys: [],
  live: true,
  place: "fake-keep",
  drawn: true,
  rules: [],
  switches: [],
  exits: [],
  outline: [],
  floor: null,
  label: null,
  stays: false,
});

const calls = vi.hoisted(() => ({ join: vi.fn() }));

vi.mock("@/bindings", () => ({
  commands: {
    mapFloorZones: () => Promise.resolve({ status: "ok", data: ZONES }),
    devMapRooms: () =>
      Promise.resolve({
        status: "ok",
        data: { rooms: [part(3, "a"), part(3, "b"), part(4, "a")], links: [] },
      }),
    devMapOutlines: () =>
      Promise.resolve({
        status: "ok",
        data: { shapes: [], doors: [], switches: [], exits: [], landmarks: [] },
      }),
    devRuleWords: () => Promise.resolve({ status: "ok", data: [] }),
    devJoinZones: calls.join,
  },
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useUi.setState({ mapFloorZones: false });
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

const drawn = (on: boolean) => {
  useUi.setState({ mapFloorZones: on });
  return render(
    <svg role="img" aria-label="map">
      <FloorZones area={keep()} level={level} r={1} />
    </svg>,
  );
};

test("the layer draws nothing while its box is off", () => {
  drawn(false);
  expect(document.querySelector("[data-floor-zones]")).toBeNull();
});

test("the layer draws the floor's zones by surface, a small one hatched", async () => {
  drawn(true);
  expect(
    await screen.findByRole("button", { name: "ground zone" }),
  ).toBeTruthy();
  const poison = screen.getByRole("button", { name: "poison water zone" });
  const hatch = poison.getAttribute("fill")?.match(/^url\(#(.+?)\)/)?.[1];
  // Not a pattern, which WebKit paints afresh for each of a floor's
  // hundreds of slivers.
  expect(document.getElementById(hatch ?? "")?.tagName).toBe("linearGradient");
  const ground = screen.getByRole("button", { name: "ground zone" });
  expect(ground.getAttribute("fill")).not.toContain("url(");
  expect(screen.queryByRole("button", { name: "lava zone" })).toBeNull();
});

test("a zone's card names its room, surface, size and heights", () => {
  expect(zoneSaid(zone({ small: true, area: 0.42 }))).toEqual([
    ["Room 3 Fake Hall", "ground, small", "0.4 m²", "floor y 0.0 to 1.0"],
  ]);
  expect(zoneSaid(zone({ room: null, name: null }))[0]?.[0]).toBe(
    "The map's one room",
  );
});

/** The keep's first floor in dev mode, with the layer on. */
async function dev() {
  useUi.setState({ mapFloorZones: true });
  const store = createPanel({
    dev: { ...OFF, on: true },
    state: state(),
    level,
  });
  render(
    <PanelContext value={store}>
      <svg role="img" aria-label="map">
        <FloorZones area={keep()} level={level} r={1} />
      </svg>
    </PanelContext>,
  );
  await screen.findByRole("button", { name: "ground zone" });
  return store;
}

const picks = () => useShell.getState().pages?.picks;
const outline = () => useShell.getState().pages?.outline;

/** Clicks the zone of `surface`, and lets the map's rooms be read. */
const click = (surface: string) =>
  act(async () => {
    fireEvent.click(screen.getByRole("button", { name: `${surface} zone` }));
  });

const hall = roomKey({ map: "FakeKeep", room: 3, part: "a" });

test("out of dev mode a zone takes no clicks", async () => {
  drawn(true);
  await screen.findByRole("button", { name: "ground zone" });
  await click("ground");
  expect(picks()).toBeUndefined();
});

test("in dev mode a click picks a floor zone and opens its room, and another click drops it", async () => {
  await dev();
  await click("ground");
  await click("poison water");
  expect(picks()).toEqual({
    map: "FakeKeep",
    room: 3,
    floor: "1F",
    ids: [0, 1],
  });
  await waitFor(() => expect(useChecks.getState().picked).toBe(hall));
  const ground = screen.getByRole("button", { name: "ground zone" });
  expect(ground.getAttribute("aria-pressed")).toBe("true");
  const lit = () => document.querySelectorAll("[data-picked-zones] path");
  expect(lit()).toHaveLength(2);
  await click("ground");
  expect(picks()?.ids).toEqual([1]);
  expect(lit()).toHaveLength(1);
  await click("poison water");
  expect(picks()).toBeUndefined();
  expect(lit()).toHaveLength(0);
});

test("a pick leaves the card of a zone of its room open", async () => {
  await dev();
  const ledge = roomKey({ map: "FakeKeep", room: 3, part: "b" });
  act(() => useChecks.setState({ picked: ledge }));
  await click("ground");
  expect(picks()?.ids).toEqual([0]);
  expect(useChecks.getState().picked).toBe(ledge);
});

test("a floor zone of another room, of no room or picked over an outline is refused, with why", async () => {
  const said = vi.spyOn(toast, "info");
  await dev();
  await click("sand");
  expect(said).toHaveBeenLastCalledWith("The game has this floor in no room");
  expect(picks()).toBeUndefined();
  await click("ground");
  await click("ice");
  expect(said).toHaveBeenLastCalledWith(
    expect.stringContaining("Those picked are in room 3"),
  );
  expect(picks()?.ids).toEqual([0]);
  act(() =>
    startOutline({
      map: "FakeKeep",
      leaf: "dungeons/fake-keep/room-03",
      room: 3,
      zone: null,
      floor: "1F",
    }),
  );
  await click("ground");
  expect(said).toHaveBeenLastCalledWith("Save or cancel the outline first");
  expect(outline()).toBeDefined();
});

test("Make a zone joins those picked into an outline whose corners drag, and a refusal shows in the card", async () => {
  const store = await dev();
  render(
    <PanelContext value={store}>
      <RoomCard
        pick={partPick({ map: "FakeKeep", room: 3, part: "a" })}
        onClose={() => {}}
      />
    </PanelContext>,
  );
  await click("ground");
  await click("poison water");
  expect(await screen.findByText("2 floor zones picked")).toBeTruthy();
  calls.join.mockResolvedValueOnce({ status: "error", error: "no floor" });
  const make = () => screen.getByRole("button", { name: "Make a zone" });
  fireEvent.click(make());
  expect((await screen.findByRole("alert")).textContent).toContain("no floor");
  expect(picks()?.ids).toEqual([0, 1]);

  calls.join.mockResolvedValueOnce({
    status: "ok",
    data: { rings: square, at: [5, 0.5, 5] },
  });
  fireEvent.click(make());
  await waitFor(() => expect(outline()).toBeDefined());
  expect(calls.join).toHaveBeenLastCalledWith("FakeKeep", [0, 1]);
  expect(outline()).toMatchObject({
    room: 3,
    zone: null,
    floor: "1F",
    closed: true,
    rings: square,
    at: [5, 0.5, 5],
  });
  expect(picks()).toBeUndefined();
  expect(
    await screen.findByRole("textbox", { name: "Name of the new zone" }),
  ).toBeTruthy();
});

test("Drop them drops every one picked", async () => {
  const store = await dev();
  render(
    <PanelContext value={store}>
      <RoomCard
        pick={partPick({ map: "FakeKeep", room: 3, part: "a" })}
        onClose={() => {}}
      />
    </PanelContext>,
  );
  await click("ground");
  fireEvent.click(await screen.findByRole("button", { name: "Drop them" }));
  expect(picks()).toBeUndefined();
});
