import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

/** Where the game has Link, none with no game. */
const game = vi.hoisted(() => ({
  here: null as null | {
    map: string;
    floor: string | null;
    at: [number, number, number];
  },
}));

vi.mock("@/bindings", () => ({
  commands: {
    mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
    mapHere: async () =>
      game.here
        ? {
            status: "ok",
            data: { yaw: 0, child: true, area: null, ...game.here },
          }
        : { status: "error", error: "no game" },
    mapUnseen: async () => ({
      status: "ok",
      data: { unmapped: [], unvisited: [] },
    }),
    gameClock: async () => ({ status: "error", error: "no game" }),
    minimapDrawer: async () => ({ status: "ok", data: null }),
  },
  events: { drawerCard: { listen: async () => () => {} } },
}));

/** Each picture's painted part, in tenths of it: `[left, top, right,
 * bottom]`. One not here doesn't load. */
const PAINTED: Record<string, [number, number, number, number]> = {
  MapTexWorldAll_00: [0, 0, 10, 10],
  FakeField_Child_00: [2, 0, 6, 10],
  Room_1F: [0, 0, 10, 10],
};

vi.mock("@/features/map-view/picture", () => ({
  loadPicture: async (name: string) => {
    if (!PAINTED[name]) throw new Error(name);
    return name;
  },
  readDrawn: ([name = ""]: string[]) => {
    const [left, top, right, bottom] = PAINTED[name] ?? [0, 0, 0, 0];
    return {
      wide: 10,
      tall: 10,
      at: (x: number, y: number) =>
        x >= left && x < right && y >= top && y < bottom,
    };
  },
}));

import { MapPanel } from "@/features/map-view";
import { field, roomed, state } from "@/features/map-view/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** Fake Field at Link's spot. */
const onField = (x: number, z: number) => ({
  map: "FakeField_Child",
  floor: null,
  at: [x, 0, z] as [number, number, number],
});

beforeEach(() => {
  useChecks.setState({ loaded: true, id: 7, rows: [], hints: [] });
});

afterEach(() => {
  cleanup();
  useUi.setState(useUi.getInitialState());
  game.here = null;
});

/** What the map named `name` shows: `[left, top, width, depth]`. */
const shown = async (name: string) =>
  (await screen.findByRole("img", { name }))
    .getAttribute("viewBox")
    ?.split(" ")
    .map((n) => Math.round(Number(n) * 10) / 10);

const FIELD = "Map of Fake Field";
/** Fake Field, 100 m by 72 m, and what it paints with 3 m round it. */
const WHOLE = [0, 0, 100, 72];
const FILLED = [17, 0, 46, 72];

const button = () => screen.getByRole("button", { name: "Fill the view" });

const panel = () =>
  render(
    <MapPanel
      state={state({ areas: [field()], pins: [] })}
      filter="map.filter"
      follow="off"
    />,
  );

const openField = () =>
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));

test("a map opens whole, or filling the view once the button's on", async () => {
  panel();
  await screen.findByRole("img", { name: "World map" });
  openField();
  expect(await shown(FIELD)).toEqual(WHOLE);

  fireEvent.click(button());
  expect(button().getAttribute("aria-pressed")).toBe("true");
  await waitFor(async () => expect(await shown(FIELD)).toEqual(FILLED));

  fireEvent.click(button());
  expect(await shown(FIELD)).toEqual(WHOLE);
});

test("a zoom by hand holds until the next map, and a double-click fills again", async () => {
  useUi.setPath("mapFill", true);
  panel();
  await screen.findByRole("img", { name: "World map" });
  openField();
  await waitFor(async () => expect(await shown(FIELD)).toEqual(FILLED));

  const zoom = () =>
    fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
  zoom();
  expect(await shown(FIELD)).not.toEqual(FILLED);
  fireEvent.doubleClick(screen.getByRole("img", { name: FIELD }));
  expect(await shown(FIELD)).toEqual(FILLED);

  zoom();
  fireEvent.click(screen.getByRole("button", { name: "World map" }));
  await screen.findByRole("img", { name: "World map" });
  openField();
  await waitFor(async () => expect(await shown(FIELD)).toEqual(FILLED));
});

const minimap = (areas = state({ areas: [field()], pins: [] })) =>
  render(
    <MapPanel state={areas} filter="map.filter" follow="following" bare />,
  );

test("the minimap always fills, with no button for it, and reaches out to Link", async () => {
  // At its painted edge, where the whole map would move over to him.
  game.here = onField(21, 36);
  minimap();
  await waitFor(async () => expect(await shown(FIELD)).toEqual(FILLED));
  expect(screen.queryByRole("button", { name: "Fill the view" })).toBeNull();

  // Past it, he still shows.
  await act(async () => {
    game.here = onField(80, 36);
  });
  await waitFor(async () => {
    const [left = 0, top, w = 0, d] = (await shown(FIELD)) ?? [];
    expect([left, top, d]).toEqual([17, 0, 72]);
    expect(left + w).toBeGreaterThan(80);
  });

  // And back on it, it fills as before.
  game.here = onField(40, 36);
  await waitFor(async () => expect(await shown(FIELD)).toEqual(FILLED));
});

test("the minimap draws a grotto's badge twice the size", async () => {
  useUi.setPath("map.follow", {
    mode: "on",
    level: { area: "FakeField", age: 0, floor: null },
  });
  useUi.setPath("mapFill", true);
  // A pin of its own stands left of the paint.
  const HELD = [7, 0, 56, 72];
  /** The grotto badge's radius. */
  const radius = async () =>
    Number(
      (await screen.findByRole("button", { name: /^Fake Field grotto/ }))
        .querySelector("circle")
        ?.getAttribute("r"),
    );
  render(<MapPanel state={roomed()} filter="map.filter" follow="on" />);
  await waitFor(async () => expect(await shown(FIELD)).toEqual(HELD));
  const big = await radius();
  cleanup();
  minimap(roomed());
  await waitFor(async () => expect(await shown(FIELD)).toEqual(HELD));
  expect(await radius()).toBeCloseTo(big * 2);
});
