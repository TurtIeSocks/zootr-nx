import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type {
  Chip,
  DevRoom,
  DevRooms,
  LinkLine,
  RoomDoor,
  RoomOutlines,
} from "@/bindings";
import { full } from "@/lib/config";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Each test's own logic version, since a map's rooms are kept for one,
 * and what the writes were asked. */
const calls = vi.hoisted(() => ({
  version: 0,
  rooms: vi.fn(),
  outlines: vi.fn(),
  add: vi.fn(),
  change: vi.fn(),
  both: vi.fn(),
  name: vi.fn(),
}));
vi.mock("@/bindings", () => {
  const ok = (data: unknown) => async () => ({ status: "ok", data });
  const no = async () => ({ status: "error", error: "no game" });
  const square = (x: number) => [
    [
      [x, 0],
      [x, 20],
      [x + 20, 20],
      [x + 20, 0],
    ],
  ];
  const drawn = (room: number, name: string, x: number) => ({
    room,
    name,
    outline: square(x),
    label: [x + 10, 10],
  });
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
      devMapRooms: calls.rooms,
      devMapOutlines: calls.outlines,
      devAddLink: calls.add,
      devChangeLink: calls.change,
      devSetBoth: calls.both,
      devNameSwitch: calls.name,
      mapGameLinks: ok([]),
      mapGameRooms: ok({
        "1F": [drawn(1, "Fake Hall", 0), drawn(2, "Fake Stair", 25)],
        B1: [drawn(3, "Fake Cellar", 0)],
      }),
    },
    events: { devLogicChanged: { listen: async () => () => {} } },
  };
});

import { MapPanel } from "@/features/map-view";
import { pickKey } from "@/features/map-view/dev-picks";
import { doorLinks, holdOf } from "@/features/map-view/door-links";
import { keep, state } from "@/features/map-view/fixture";
import { partUnder } from "@/features/map-view/room-under";
import { switchSpread } from "@/features/map-view/rooms";

const MAP = "FakeKeep";
const HALL = "dungeons/fake-keep/room-01-fake-hall";
const STAIR = "dungeons/fake-keep/room-02-fake-stair";
const CELLAR = "dungeons/fake-keep/room-03-fake-cellar";
const GATE = 77;
const WEST = "Door · Fake Hall <-> Fake Stair";

const part = (
  room: number,
  leaf: string,
  name: string,
  patch: Partial<DevRoom> = {},
): DevRoom => ({
  room,
  part: "a",
  leaf,
  name,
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
  heights: [],
  measured: false,
  height: null,
  stays: false,
  both_ages: null,
  ...patch,
});

/** The hall, the stair with a drawn ledge `b`, and the cellar, which holds
 * the switch. */
const PARTS: DevRoom[] = [
  part(1, HALL, "Fake Hall"),
  part(2, STAIR, "Fake Stair"),
  part(2, STAIR, "Fake Stair", {
    part: "b",
    part_name: "Fake Ledge",
    floor: "1F",
    label: [40, 5],
    outline: [
      [
        [35, 0],
        [35, 10],
        [45, 10],
        [45, 0],
      ],
    ],
  }),
  part(3, CELLAR, "Fake Cellar", {
    switches: [
      {
        hash: GATE,
        name: "Fake Gate Switch",
        needs: "always",
        why: "",
        guess: false,
        names: [],
      },
    ],
  }),
];

const gate: Chip = { kind: "switch", hash: GATE };
const key: Chip = { kind: "key", door: "8" };

const link = (
  [leaf, from]: [string, number],
  to: number,
  chips: Chip[] = [],
  rest = "always",
  patch: Partial<LinkLine> = {},
): LinkLine => ({
  line: {
    what: "link",
    needs: [...chips.map((c) => c.kind), rest].join(" and "),
    why: "",
    evidence: [],
    guess: false,
    yours: true,
    at: { path: `${leaf}/links.drawn.toml`, line: 1 },
  },
  leaf,
  from_room: from,
  from: "a",
  to,
  to_part: "a",
  via: "door",
  off: false,
  both_ages: null,
  ends: null,
  asks: { chips, rest },
  names: chips,
  ...patch,
});

const door = (
  id: string,
  at: [number, number, number],
  sides: [number, number] | null,
  patch: Partial<RoomDoor> = {},
): RoomDoor => ({
  id,
  at,
  floor: "1F",
  sides: sides && [
    { room: sides[0], part: "a" },
    { room: sides[1], part: "a" },
  ],
  lock: null,
  boss: false,
  into: [],
  ...patch,
});

/** A switch's door, a small-key one with two or three keys past it, a
 * boss's, and one that opens freely. */
const DOORS = [
  door("7", [5, 0, 30], [1, 2]),
  door("8", [15, 0, 30], [1, 3], {
    lock: "8",
    into: [{ part: "3", keys: [2, 3] }],
  }),
  door("9", [25, 0, 30], [2, 3], { boss: true }),
  door("10", [35, 0, 30], null),
];

const LINKS = [
  link([HALL, 1], 2, [gate]),
  link([STAIR, 2], 1, [gate]),
  link([HALL, 1], 3, [key]),
];

/** What a map answers: its links and its doors. */
function answer(links = LINKS, doors = DOORS) {
  const rooms: DevRooms = { rooms: PARTS, links };
  const outlines: RoomOutlines = {
    shapes: [],
    doors,
    switches: [{ hash: GATE, at: [12, 0, 12], floor: "B1" }],
    exits: [],
    landmarks: [],
  };
  calls.rooms.mockImplementation(async () => ({ status: "ok", data: rooms }));
  calls.outlines.mockImplementation(async () => ({
    status: "ok",
    data: outlines,
  }));
}

/** Only the Doors layer on. */
const layers = {
  mapGameRooms: false,
  mapDevGameRooms: false,
  mapLinks: false,
  mapDerived: false,
  mapDoors: true,
  mapLandmarks: false,
};

beforeEach(() => {
  vi.clearAllMocks();
  calls.version++;
  for (const write of [calls.add, calls.change, calls.both, calls.name])
    write.mockImplementation(async () => ({ status: "ok", data: null }));
  answer();
});

afterEach(() => {
  cleanup();
  useUi.setState({ mapDev: false, ...layers });
  useChecks.setState({ picked: null });
  useShell.setPath("pages.mapPick", undefined);
});

/** The panel in dev mode on the keep's `floor`. */
async function shown(patch: Partial<typeof layers> = {}, floor = "1F") {
  useConfig.setPath("config", full({ dev_tools: true }));
  useUi.setState({ mapDev: true, ...layers, ...patch });
  useUi.setPath("map.follow", {
    mode: "off",
    level: { area: keep().name, age: 0, floor },
  });
  useChecks.setState({ loaded: true, id: 7, rows: [], stones: [] });
  render(<MapPanel state={state()} filter="map.filter" follow="off" list />);
  await screen.findByRole("region", { name: "Checks on the map" });
}

const found = (selector: string) =>
  waitFor(() => {
    const el = document.querySelector(selector);
    if (!el) throw new Error(`no ${selector}`);
    return el;
  });
/** The card open, once it's headed `heading`. */
const card = async (heading: string) => {
  await screen.findByRole("heading", { name: heading });
  return screen.getByRole("region", { name: "Room detail" });
};
const open = (kind: "door" | "switch", id: string) =>
  act(() => useChecks.setPath("picked", pickKey({ kind, map: MAP, id })));
const press = async (name: string | RegExp) =>
  fireEvent.click(await screen.findByRole("button", { name }));

test("each door draws by what holds it shut, a small-key one with its keys", async () => {
  await shown();
  await found("[data-door='7']");
  const holds = [...document.querySelectorAll("[data-door]")].map((d) => [
    d.getAttribute("data-door"),
    d.getAttribute("data-hold"),
  ]);
  expect(holds).toEqual([
    ["7", "switch"],
    ["8", "key"],
    ["9", "boss"],
    ["10", "free"],
  ]);
  expect((await found("[data-door='8'] [data-keys]")).textContent).toBe(
    "🔑2–3",
  );
});

test("a click on a door opens its card, with only the Doors layer on", async () => {
  await shown();
  fireEvent.click(await found("[data-door='7']"));
  expect((await card(WEST)).textContent).toContain(
    "Fake Gate Switch · Fake Cellar",
  );
});

test("a click on a switch's chip opens its card, which says what it opens", async () => {
  await shown();
  open("door", "7");
  await press("Fake Gate Switch · Fake Cellar");
  await card("Switch · Fake Gate Switch");
  await press("Door Fake Hall <-> Fake Stair");
  await card(WEST);
});

test("a line leads from a door to a letter where its switch is on another floor, and a click on it goes there", async () => {
  await shown({ mapDoors: false });
  open("door", "7");
  const letter = await found(`[data-switch-line='${GATE}'] [data-letter]`);
  expect(letter.textContent).toBe("A");
  expect(document.querySelector("[data-switch]")).toBeNull();
  fireEvent.click(letter);
  expect((await found(`[data-switch='${GATE}']`)).tagName).toBe("g");
  expect((await found("[data-letter]")).textContent).toBe("A");
  fireEvent.click(await found(`[data-switch='${GATE}']`));
  await card("Switch · Fake Gate Switch");
});

test("a chip taken off writes the rule both ways, less it", async () => {
  await shown();
  open("door", "7");
  await press("Take off Fake Gate Switch · Fake Cellar");
  await waitFor(() =>
    expect(calls.change).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 2, to_part: "a", via: "door" },
      { needs: { chips: [], rest: "always" }, via: "door" },
      "too",
    ),
  );
});

test("a switch clicked on another floor joins the rule of the door that asks", async () => {
  await shown({}, "B1");
  open("door", "8");
  await press("Add a switch to the door from 1a");
  expect(
    await screen.findByText(/Click the switch, on any floor/),
  ).toBeTruthy();
  fireEvent.click(await found(`[data-switch='${GATE}']`));
  await waitFor(() =>
    expect(calls.change).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 3, to_part: "a", via: "door" },
      { needs: { chips: [key, gate], rest: "always" }, via: "door" },
      "alone",
    ),
  );
  expect(useShell.getState().pages?.mapPick).toBeUndefined();
});

test("a small key is offered only on a small-key door", async () => {
  answer([link([HALL, 1], 2), link([HALL, 1], 3)]);
  await shown();
  open("door", "7");
  await screen.findByText("Also needs");
  expect(screen.queryByRole("button", { name: "+ Small key" })).toBeNull();
  open("door", "8");
  await press("+ Small key");
  await waitFor(() =>
    expect(calls.change).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 3, to_part: "a", via: "door" },
      { needs: { chips: [key], rest: "always" }, via: "door" },
      "alone",
    ),
  );
});

test("a boss's door edits the link into the boss's room, its key not on offer", async () => {
  answer([...LINKS, link([STAIR, 2], 3, [], "push")]);
  await shown();
  open("door", "9");
  expect(
    (await card("Door · Fake Stair <-> Fake Cellar")).textContent,
  ).toContain("Boss door · logic asks its key by itself");
  expect(screen.queryByRole("button", { name: "+ Small key" })).toBeNull();
  expect(
    screen.getByRole<HTMLInputElement>("textbox", {
      name: "Needs of the door from 2a",
    }).value,
  ).toBe("push");
});

test("a door whose ways differ shows a rule each, and one can stand for both", async () => {
  answer([link([HALL, 1], 2, [gate]), link([STAIR, 2], 1)]);
  await shown();
  open("door", "7");
  await screen.findByRole("heading", { name: "From Fake Hall" });
  await screen.findByRole("heading", { name: "From Fake Stair" });
  await press("Use the rule from fake hall both ways");
  await waitFor(() =>
    expect(calls.both).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 2, to_part: "a", via: "door" },
      true,
    ),
  );
});

test("a way edited until it reads as the other stays apart", async () => {
  answer([link([HALL, 1], 2, [gate]), link([STAIR, 2], 1)]);
  await shown();
  open("door", "7");
  calls.version++;
  answer([link([HALL, 1], 2), link([STAIR, 2], 1)]);
  await press("Take off Fake Gate Switch · Fake Cellar");
  await waitFor(() =>
    expect(screen.queryByText(/Fake Gate Switch/)).toBeNull(),
  );
  await press("Add a switch to the door from 1a");
  expect(screen.queryByRole("heading", { name: "Both ways" })).toBeNull();
});

test("a way turns off alone, and one no link has takes the other's rule", async () => {
  await shown();
  open("door", "7");
  fireEvent.click(
    await screen.findByRole("checkbox", {
      name: "From Fake Hall to Fake Stair",
    }),
  );
  await waitFor(() =>
    expect(calls.change).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 2, to_part: "a", via: "door" },
      { off: true },
      "alone",
    ),
  );
  open("door", "8");
  const back = await screen.findByRole("checkbox", {
    name: "From Fake Cellar to Fake Hall",
  });
  expect(back.getAttribute("aria-checked")).toBe("false");
  fireEvent.click(back);
  await waitFor(() =>
    expect(calls.both).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 3, to_part: "a", via: "door" },
      true,
    ),
  );
});

test("a door with no link says so, and links its two sides with its key", async () => {
  answer([]);
  await shown();
  open("door", "8");
  await screen.findByText("Not linked");
  await press("Link its two sides");
  await waitFor(() =>
    expect(calls.add).toHaveBeenCalledWith(
      { leaf: HALL, from: "a", to: 3, to_part: "a", via: "door" },
      { chips: [key], rest: "always" },
      "",
      true,
    ),
  );
});

test("a door off the map, or with one room on both sides, says why it has no rule", async () => {
  answer(LINKS, [door("10", [35, 0, 30], null), door("11", [5, 0, 5], [1, 1])]);
  await shown();
  open("door", "10");
  await screen.findByText(/It leads off the map/);
  open("door", "11");
  await screen.findByText(/draw a zone behind it/);
});

test("a switch is renamed by its hash", async () => {
  await shown();
  open("switch", `${GATE}`);
  const name = await screen.findByRole("textbox", {
    name: "Name of this switch",
  });
  fireEvent.change(name, { target: { value: "Fake Lever" } });
  const form = name.closest("form");
  if (!form) throw new Error("no form");
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(calls.name).toHaveBeenCalledWith(CELLAR, GATE, "Fake Lever"),
  );
});

test("Pick on the map fills in where a new link goes, but for the part it leaves", async () => {
  await shown();
  act(() =>
    useChecks.setPath("picked", pickKey({ kind: "room", map: MAP, id: "1:a" })),
  );
  await press(/^Links/);
  await press("Add a link");
  await press("Pick on the map");
  await found("[data-part-surface]");
  const { mapPick } = useShell.getState().pages ?? {};
  if (mapPick?.want !== "part") throw new Error("nothing asked");
  expect(mapPick.take({ room: 1, part: "a" })).toBe(
    "A link goes to another room or zone of this place",
  );
  act(() => {
    expect(mapPick.take({ room: 2, part: "b" })).toBeUndefined();
  });
  await waitFor(() =>
    expect(
      screen.getByRole("combobox", { name: "Where the new link goes" })
        .textContent,
    ).toContain("Fake Ledge"),
  );
});

test("a click on the map names the zone drawn there on its floor, or else the room", () => {
  const game = [
    {
      room: 2,
      name: "Fake Stair",
      outline: [
        [
          [25, 0],
          [25, 20],
          [45, 20],
          [45, 0],
        ],
      ],
      label: [35, 10],
    },
  ] as Parameters<typeof partUnder>[1];
  const at = (floor: string, p: [number, number]) => {
    const got = partUnder(PARTS, game, floor, p);
    return typeof got === "string" ? got : `${got.room}${got.part}`;
  };
  expect(at("1F", [40, 5])).toBe("2b");
  expect(at("1F", [30, 15])).toBe("2a");
  expect(at("B1", [40, 5])).toBe("2a");
  expect(at("1F", [5, 5])).toBe("No room there: click in one");
  // An area is one room and shows no floor, though its zones say one.
  const area = PARTS.filter((r) => r.room === 2);
  expect(partUnder(area, null, null, [40, 5])).toBe(area[1]);
});

test("a door's own link is the walk through it, not a hover over it or a way closed for good", () => {
  const west = door("7", [5, 0, 30], [1, 2]);
  const walk = link([HALL, 1], 2, [gate], "always", { via: "walk" });
  const hover = link([HALL, 1], 2, [], "always", { via: "hover" });
  const never = link([HALL, 1], 2, [], "never", { via: "door" });
  const back = link([STAIR, 2], 1, [], "always", { via: "walk" });
  const own = doorLinks(west, [never, hover, walk, back]);
  expect(own.there).toBe(walk);
  expect(own.back).toBe(back);
  expect(own.others).toEqual([never, hover]);
  expect(holdOf(west, [never, hover, walk, back])).toBe("switch");
  expect(holdOf(west, [hover, back])).toBe("free");
});

test("switches one fight sets stand apart, each to click", () => {
  const at: [number, number, number] = [10, 0, 10];
  const spots = switchSpread(
    [
      { hash: 1, at, floor: "1F" },
      { hash: 2, at, floor: "1F" },
      { hash: 3, at, floor: "B1" },
    ],
    "1F",
    2,
  );
  const [a, b] = [spots.get("1"), spots.get("2")];
  if (!a || !b) throw new Error("a switch has no spot");
  expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeCloseTo(4);
  expect(spots.has("3")).toBe(false);
});
