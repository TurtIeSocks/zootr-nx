import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevRooms, Piece, RoomOutlines, Warning } from "@/bindings";
import { full } from "@/lib/config";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** Each test's own logic version, since a map's signs are kept for one,
 * and what the writes were asked. */
const calls = vi.hoisted(() => ({
  version: 0,
  signs: vi.fn(),
  mapped: vi.fn(),
}));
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
        data: { disk: true, error: null, rules: {}, version: calls.version },
      }),
      devMapParts: ok([]),
      devShortcuts: ok([]),
      devRuleWords: ok([]),
      devRuleCheck: ok(null),
      devMapRooms: ok({ rooms: [ledge], links: [] } satisfies DevRooms),
      devMapOutlines: ok({
        shapes: [],
        doors: [],
        switches: [],
        exits: [],
        landmarks: [],
      } satisfies RoomOutlines),
      devMapSigns: calls.signs,
      devSetMapped: calls.mapped,
      mapGameLinks: ok([]),
      mapGameRooms: ok({}),
    },
    events: { devLogicChanged: { listen: async () => () => {} } },
  };
});

import { MapPanel } from "@/features/map-view";
import { keep, state } from "@/features/map-view/fixture";

const HALL = "dungeons/fake-keep/room-01-fake-hall";

const ledge = vi.hoisted(() => ({
  room: 1,
  part: "b",
  leaf: "dungeons/fake-keep/room-01-fake-hall",
  name: "Fake Hall",
  part_name: "Fake Ledge",
  checks: [],
  keys: [],
  live: true,
  place: "fake-keep",
  drawn: true,
  rules: [],
  switches: [],
  exits: [],
  outline: [],
  floor: "1F",
  label: null,
  heights: [],
  measured: false,
  height: null,
  stays: false,
  both_ages: null,
}));

const piece = (hash: string, what: string, floor = "1F"): Piece => ({
  hash,
  what,
  at: [10, 0, 10],
  floor,
});

/** A puzzle of a switch and three lifts, one a floor down. */
const PUZZLE: Warning = {
  id: "1a2b3c4d",
  at: [10, 0, 10],
  floor: "1F",
  room: "Fake Hall",
  leaf: HALL,
  puzzle: {
    graph: 0x1a2b3c4d,
    name: "FakeLifts",
    pieces: [
      piece("1", "switch"),
      piece("2", "lift"),
      piece("3", "lift"),
      piece("4", "lift", "B1"),
    ],
    flags: ["FakeFlag", "#0badcafe"],
  },
};

const ZONE: Warning = {
  id: "1b",
  at: [30, 0, 30],
  floor: "1F",
  room: "Fake Hall",
  leaf: HALL,
  puzzle: null,
};

beforeEach(() => {
  vi.clearAllMocks();
  calls.version++;
  calls.signs.mockImplementation(async () => ({
    status: "ok",
    data: [PUZZLE, ZONE],
  }));
  calls.mapped.mockImplementation(async () => ({ status: "ok", data: null }));
});

afterEach(() => {
  cleanup();
  useUi.setState({ mapDev: false, mapSigns: false });
  useChecks.setState({ picked: null });
});

/** The panel in dev mode on the keep's first floor. */
async function shown(mapSigns = true) {
  useConfig.setPath("config", full({ dev_tools: true }));
  useUi.setState({ mapDev: true, mapSigns });
  useUi.setPath("map.follow", {
    mode: "off",
    level: { area: keep().name, age: 0, floor: "1F" },
  });
  useChecks.setState({ loaded: true, id: 7, rows: [], hints: [] });
  render(<MapPanel state={state()} filter="map.filter" follow="off" list />);
  await screen.findByRole("region", { name: "Checks on the map" });
}

const found = (selector: string) =>
  waitFor(() => {
    const el = document.querySelector(selector);
    if (!el) throw new Error(`no ${selector}`);
    return el;
  });

/** Clicks sign `id`, and the card it opens, headed `heading`. */
async function opened(id: string, heading: string) {
  fireEvent.click(await found(`[data-sign='${id}']`));
  await screen.findByRole("heading", { name: heading });
  return screen.getByRole("region", { name: "Room detail" });
}

test("the game's graphs are read only once the layer is on, and its label counts what's left", async () => {
  await shown(false);
  fireEvent.click(screen.getByRole("button", { name: "Debug" }));
  expect(calls.signs).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("checkbox", { name: "Not mapped" }));
  await screen.findByRole("checkbox", { name: "Not mapped (2)" });
  expect(calls.signs).toHaveBeenCalledTimes(1);
  expect(document.querySelectorAll("[data-sign]")).toHaveLength(2);
});

test("a puzzle's card lists its pieces and flags, and marks the pieces on this floor while it's open", async () => {
  await shown();
  await found("[data-sign]");
  expect(document.querySelector("[data-sign-piece]")).toBeNull();
  const card = await opened("1a2b3c4d", "⚠️ Fake Hall puzzle");
  for (const text of ["switch", "3 × lift", "FakeFlag", "#0badcafe"])
    expect(card.textContent).toContain(text);
  await found("[data-sign-piece]");
  expect(
    [...document.querySelectorAll("[data-sign-piece]")].map((p) =>
      p.getAttribute("data-sign-piece"),
    ),
  ).toEqual(["1", "2", "3"]);
  fireEvent.click(screen.getByRole("button", { name: "Close room detail" }));
  await waitFor(() =>
    expect(document.querySelector("[data-sign-piece]")).toBeNull(),
  );
});

test("Mapped waits for a reason, then notes it with the puzzle's room", async () => {
  await shown();
  await opened("1a2b3c4d", "⚠️ Fake Hall puzzle");
  const mapped = screen.getByRole("button", { name: "Mapped" });
  expect(mapped).toHaveProperty("disabled", true);
  fireEvent.change(screen.getByRole("textbox", { name: "Why it's mapped" }), {
    target: { value: "the lifts are a shortcut" },
  });
  await act(async () => fireEvent.click(mapped));
  expect(calls.mapped).toHaveBeenCalledWith(
    HALL,
    0x1a2b3c4d,
    "the lifts are a shortcut",
  );
});

test("a cut-off zone's card has no Mapped button and opens the zone's own", async () => {
  await shown();
  await opened("1b", "⚠️ Fake Hall, cut off");
  expect(screen.queryByRole("button", { name: "Mapped" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /^Open .*Fake Ledge/ }));
  await waitFor(() => expect(useChecks.getState().picked).toMatch(/^room:/));
});
