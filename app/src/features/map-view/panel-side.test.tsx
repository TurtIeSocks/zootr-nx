import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Area, DevRoom } from "@/bindings";
import { full } from "@/lib/config";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { drag, flatMap, found } from "@/test/map-points";

const part = (room: number, leaf: string, name: string): DevRoom => ({
  room,
  part: "a",
  leaf,
  name,
  part_name: null,
  checks: [],
  keys: [],
  live: true,
  place: "fake",
  drawn: true,
  rules: [],
  switches: [],
  exits: [],
  outline: [],
  floor: null,
  label: null,
  heights: [],
  measured: false,
  height: null,
  stays: false,
  both_ages: null,
});

/** The rooms read, by a logic version of each test's own: a map's are
 * kept for a version. */
const answers = vi.hoisted(() => ({ rooms: vi.fn(), version: 0 }));
vi.mock("@/bindings", () => {
  const ok = (data: unknown) => async () => ({ status: "ok", data });
  const no = async () => ({ status: "error", error: "no game" });
  return {
    commands: {
      mapPopOut: ok(null),
      mapStates: no,
      mapHere: ok(null),
      gameClock: no,
      mapUnseen: ok({ unmapped: [], unvisited: [] }),
      plandoPins: ok({ pins: [], spots: [] }),
      devLogicWatch: ok(null),
      devLogic: async () => ({
        status: "ok",
        data: { disk: true, error: null, rules: {}, version: answers.version },
      }),
      devMapParts: ok([]),
      devShortcuts: ok([]),
      devRuleWords: ok([]),
      devRuleCheck: ok(null),
      devMapRooms: answers.rooms,
      devMapOutlines: ok({
        shapes: [],
        doors: [],
        switches: [],
        exits: [],
        landmarks: [],
      }),
      mapGameLinks: ok([]),
      mapGameRooms: ok({
        "1F": [
          {
            room: 3,
            name: "Fake Hall",
            outline: [
              [
                [0, 0],
                [0, 10],
                [10, 10],
              ],
            ],
            label: [5, 5],
          },
        ],
      }),
    },
    events: { devLogicChanged: { listen: async () => () => {} } },
  };
});

import { MapPanel } from "@/features/map-view";
import { field, keep, state } from "@/features/map-view/fixture";

const layers = {
  mapGameRooms: true,
  mapLinks: false,
  mapDerived: false,
  mapDoors: false,
  mapLandmarks: false,
};

beforeEach(() => {
  answers.version++;
  answers.rooms.mockImplementation(async (map: string) => ({
    status: "ok",
    data: {
      rooms: [
        map === "FakeKeep"
          ? part(3, "dungeons/fake-keep/room-03-fake-hall", "Fake Hall")
          : part(0, "areas/fake-field", "Fake Field"),
      ],
      links: [],
    },
  }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  useUi.setState({ mapDev: false, ...layers });
  useChecks.setState({ picked: null });
});

/** The panel in dev mode at `area`, with its list, and no logic layer on. */
async function shown(area: Area, floor: string | null) {
  useConfig.setPath("config", full({ dev_tools: true }));
  useUi.setState({ mapDev: true, ...layers });
  useUi.setPath("map.follow", {
    mode: "off",
    level: { area: area.name, age: 0, floor },
  });
  useChecks.setState({ loaded: true, id: 7, rows: [], stones: [] });
  const base = state();
  const areas = base.areas.map((a) => (a.name === area.name ? area : a));
  render(
    <MapPanel
      state={{ ...base, areas }}
      filter="map.filter"
      follow="off"
      list
    />,
  );
  await screen.findByRole("region", { name: "Checks on the map" });
}

const list = () => screen.queryByRole("region", { name: "Checks on the map" });
const card = () => screen.findByRole("region", { name: "Room detail" });

test("a click on a game room opens its card in the list's place with no logic layer on, and its close brings the list back", async () => {
  await shown(keep(), "1F");
  await screen.findByText("3 Fake Hall");
  const hall = document.querySelector('[data-game-room="3"]');
  if (!hall) throw new Error("no room 3");
  fireEvent.click(hall);
  expect((await card()).textContent).toContain("Fake Hall");
  expect(list()).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Close room detail" }));
  await waitFor(() => expect(list()).not.toBeNull());
});

test("a click on the map where nothing is closes the card, and a drag, a shift click or a mark's own press doesn't", async () => {
  flatMap();
  await shown(keep(), "1F");
  await screen.findByText("3 Fake Hall");
  const hall = found('[data-game-room="3"]');
  const picture = found("image[data-ground]");
  const map = found("svg:has(> image[data-ground])");
  drag(hall, [[5, 5]]);
  await card();

  drag(map, [
    [50, 50],
    [90, 50],
  ]);
  fireEvent.pointerDown(map, { shiftKey: true });
  fireEvent.click(map, { shiftKey: true });
  fireEvent.pointerDown(hall);
  fireEvent.click(map);
  expect(list()).toBeNull();

  for (const ground of [picture, map]) {
    drag(ground, [[50, 50]]);
    await waitFor(() => expect(list()).not.toBeNull());
    // A double-click's second, on what the wider map put under it.
    fireEvent.pointerDown(hall);
    fireEvent.click(hall, { detail: 2 });
    expect(list()).not.toBeNull();
    drag(hall, [[5, 5]]);
    await card();
  }
});

test("an area's own card opens from its button with no logic layer on", async () => {
  await shown(field(), null);
  fireEvent.click(await screen.findByRole("button", { name: "Area" }));
  expect((await card()).textContent).toContain("Fake Field");
});

test("an area's card has no name to give: the area is its one room", async () => {
  await shown(field(), null);
  fireEvent.click(await screen.findByRole("button", { name: "Area" }));
  await screen.findByRole("button", { name: "Close room detail" });
  await screen.findByText("Draw a zone", { selector: "section *" });
  expect(screen.queryByRole("textbox", { name: /^Name of this/ })).toBeNull();
});

test("another age keeps the card open, on its namesake there or else the area", async () => {
  const zone = (key: string, name: string): DevRoom => ({
    ...part(0, "areas/fake-field", "Fake Field"),
    part: key,
    part_name: name,
  });
  answers.rooms.mockImplementation(async (map: string) => ({
    status: "ok",
    data: {
      rooms: [
        part(0, "areas/fake-field", "Fake Field"),
        ...(map === "FakeField_Child"
          ? [zone("b", "Fake Bank"), zone("c", "Fake Bridge")]
          : [zone("d", "Fake Bank")]),
      ],
      links: [],
    },
  }));
  await shown(field({ maps: ["FakeField_Child", "FakeField_Adult"] }), null);
  const age = async (name: string, to: string) => {
    fireEvent.click(screen.getByRole("button", { name }));
    await waitFor(() => expect(useChecks.getState().picked).toBe(to));
    expect(await card()).toBeTruthy();
  };
  act(() => useChecks.setPath("picked", "room:FakeField_Child#0:b"));
  await card();
  await age("Adult", "room:FakeField_Adult#0:d");
  await age("Child", "room:FakeField_Child#0:b");
  act(() => useChecks.setPath("picked", "room:FakeField_Child#0:c"));
  await age("Adult", "room:FakeField_Adult#0:a");
});

test("the card says why a map's logic can't be read", async () => {
  answers.rooms.mockImplementation(async () => ({
    status: "error",
    error: "a rule names no word",
  }));
  await shown(keep(), "1F");
  await screen.findByText("3 Fake Hall");
  act(() => useChecks.setPath("picked", "room:FakeKeep#3:a"));
  await card();
  expect(await screen.findByText("a rule names no word")).toBeTruthy();
});

const TOOLS = ["Area", "Draw a zone", "Edit zones", "Ruler", "Clear the zones"];
const tools = () =>
  TOOLS.filter((name) => screen.queryByRole("button", { name }));

test("the tools show while debug is on, Area on an area's map alone", async () => {
  await shown(field(), null);
  await screen.findByRole("button", { name: "Area" });
  expect(tools()).toEqual(TOOLS);
  act(() => useUi.setState({ mapDev: false }));
  expect(tools()).toEqual([]);
  cleanup();
  await shown(keep(), "1F");
  expect(tools()).toEqual(TOOLS.slice(1));
});

test("Edit zones turns on and off, and puts the ruler away", async () => {
  await shown(field(), null);
  const pages = () => useShell.getState().pages;
  fireEvent.click(await screen.findByRole("button", { name: "Ruler" }));
  fireEvent.click(screen.getByRole("button", { name: "Edit zones" }));
  expect(pages()).toMatchObject({ editZones: true, ruler: undefined });
  fireEvent.click(screen.getByRole("button", { name: "Edit zones" }));
  expect(pages()?.editZones).toBe(false);
});

test("Edit zones and Draw a zone bring the Zones layer back", async () => {
  await shown(field(), null);
  for (const name of ["Edit zones", "Draw a zone"]) {
    act(() => useUi.setState({ mapZones: false }));
    const button = await screen.findByRole("button", { name });
    expect(button.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(button);
    expect(useUi.getState().mapZones).toBe(true);
    expect(button.getAttribute("aria-pressed")).toBe("true");
  }
});

test("debug going off puts the ruler and the pen away", async () => {
  await shown(field(), null);
  const pages = () => useShell.getState().pages;
  for (const [name, out] of [
    ["Ruler", () => pages()?.ruler],
    ["Draw a zone", () => pages()?.pen],
  ] as const) {
    act(() => useUi.setState({ mapDev: true }));
    fireEvent.click(await screen.findByRole("button", { name }));
    expect(out()).toBe(true);
    act(() => useUi.setState({ mapDev: false }));
    expect(out()).toBeUndefined();
  }
});
