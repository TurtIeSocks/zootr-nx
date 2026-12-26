import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { StoreApi } from "zustand";
import {
  commands,
  type DevRoom,
  type DevRooms,
  type LinkLine,
  type RoomOutlines,
} from "@/bindings";
import { closeCard } from "@/features/map-view/dev-picks";
import type { DevView } from "@/features/map-view/dev-view";
import { state } from "@/features/map-view/fixture";
import {
  addCorner,
  closeRing,
  startOutline,
} from "@/features/map-view/outline-draft";
import {
  createPanel,
  type Panel,
  PanelContext,
} from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { partPick, roomKey } from "@/features/map-view/rooms-data";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
  useShell.setPath("pages.outline", undefined);
});

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const MAP = "FakeKeep_Child";
const HALL = "dungeons/fake-keep/room-02-fake-hall";
const STAIR = "dungeons/fake-keep/room-03-fake-stair";

const part = (
  room: number,
  key: string,
  leaf: string,
  patch: Partial<DevRoom> = {},
): DevRoom => ({
  room,
  part: key,
  leaf,
  name: room === 2 ? "Fake Hall" : "Fake Stair",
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
  ...patch,
});

const link = (
  from: [number, string, string],
  to: [number, string],
  via: string,
  needs: string,
  guess = false,
): LinkLine => ({
  line: {
    what: "link",
    needs,
    why: "",
    evidence: [],
    guess,
    yours: true,
    at: { path: `${from[2]}/links.drawn.toml`, line: 1 },
  },
  leaf: from[2],
  from_room: from[0],
  from: from[1],
  to: to[0],
  to_part: to[1],
  via,
  off: false,
  asks: { chips: [], rest: needs },
  names: [],
});

/** The hall, its ledge zone `b`, and the stair beyond: a pair of walks
 * between hall and stair, and a drop off the ledge. */
const ROOMS: DevRooms = {
  rooms: [
    part(2, "a", HALL, {
      checks: ["1"],
      rules: [
        {
          hash: "1",
          needs: "",
          why: "",
          guess: false,
          kind: "sword",
          names: [],
        },
      ],
      switches: [
        {
          hash: 77,
          name: "switch:fake-gate",
          needs: "bombs",
          why: "",
          guess: true,
          names: [],
        },
      ],
      exits: [{ hash: 5, name: "To the fake field" }],
    }),
    part(2, "b", HALL, { part_name: "Fake Ledge" }),
    part(3, "a", STAIR),
  ],
  links: [
    link([2, "a", HALL], [3, "a"], "walk", "bombs", true),
    link([3, "a", STAIR], [2, "a"], "walk", "bombs"),
    link([2, "b", HALL], [2, "a"], "drop", "always"),
  ],
};

const OUTLINES: RoomOutlines = {
  shapes: [
    {
      room: 2,
      part: "a",
      floor: "1F",
      rings: [],
      label: [10, 2, 30],
      drawn: false,
    },
  ],
  doors: [],
  switches: [],
  landmarks: [],
};

/** A panel in dev mode, its logic at `version`: each test its own. */
function panel(version: number, reload = vi.fn()): StoreApi<Panel> {
  const dev: DevView = {
    on: true,
    undealt: new Set(),
    pinned: new Set(),
    logic: { disk: true, error: null, rules: {}, version },
    reload,
  };
  return createPanel({
    dev,
    state: state(),
    level: { area: "FakeKeep", age: 0, floor: "1F" },
    all: [row("1", "Fake Keep", "Pot")],
  });
}

const mock = (rooms = ROOMS) => {
  vi.spyOn(commands, "devMapRooms").mockImplementation(() => ok(rooms));
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() => ok(OUTLINES));
  vi.spyOn(commands, "devRuleWords").mockImplementation(() =>
    ok([
      { word: "bombs", doc: "" },
      { word: "bow", doc: "adult and item:bow" },
      { word: "hookshot", doc: "" },
    ]),
  );
  return vi
    .spyOn(commands, "devRuleCheck")
    .mockImplementation((_, text) =>
      ok(text.includes("fake") ? "fake-word isn't a word" : null),
    );
};

const shown = (store: StoreApi<Panel>, part: string) => (
  <PanelContext value={store}>
    <RoomCard pick={partPick({ map: MAP, room: 2, part })} onClose={() => {}} />
  </PanelContext>
);

const card = (store: StoreApi<Panel>, part = "a") => render(shown(store, part));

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

const LINK = "the link to 3 Fake Stair by walk";

test("a moved room's card shows a pair once, ticked both ways, and counts what's unreviewed", async () => {
  mock();
  card(panel(1));
  expect(await screen.findByText("2 unreviewed")).toBeTruthy();
  expect(
    screen
      .getByRole("checkbox", { name: `Both ways: ${LINK}` })
      .getAttribute("aria-checked"),
  ).toBe("true");
  const into = screen.getByRole("heading", { name: "Links in" }).parentElement;
  if (!into) throw new Error("no Links in");
  expect(within(into).getByText("from 2b Fake Ledge")).toBeTruthy();
  expect(within(into).queryByText(/from 3/)).toBeNull();
});

test("a rule that doesn't read is marked, and saves once it does", async () => {
  mock();
  const change = vi
    .spyOn(commands, "devChangeLink")
    .mockImplementation(() => ok(null));
  const reload = vi.fn();
  card(panel(2, reload));
  const needs = await screen.findByRole("textbox", {
    name: `Needs of ${LINK}`,
  });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  const saveButton = within(form).getByRole("button", { name: "Save" });
  fireEvent.change(needs, { target: { value: "fake" } });
  expect(await within(form).findByRole("alert")).toBeTruthy();
  expect(form.hasAttribute("data-refused")).toBe(true);
  expect(saveButton.hasAttribute("disabled")).toBe(true);
  fireEvent.change(needs, { target: { value: "hookshot" } });
  await waitFor(() => expect(within(form).queryByRole("alert")).toBeNull());
  fireEvent.click(saveButton);
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(change).toHaveBeenCalledWith(
    { leaf: HALL, from: "a", to: 3, to_part: "a", via: "walk" },
    { needs: { chips: [], rest: "hookshot" }, why: "" },
    "paired",
  );
});

test("the rule box offers the place's words, and Tab takes one", async () => {
  mock();
  card(panel(3));
  const needs = await screen.findByRole("textbox", {
    name: `Needs of ${LINK}`,
  });
  fireEvent.change(needs, { target: { value: "bombs or ho" } });
  const list = await screen.findByRole("list", {
    name: `Words for Needs of ${LINK}`,
  });
  expect(within(list).getByText("hookshot")).toBeTruthy();
  fireEvent.keyDown(needs, { key: "Tab" });
  expect((needs as HTMLInputElement).value).toBe("bombs or hookshot");
});

test("a check's box shows its kind's need, and a rule typed with its why replaces it", async () => {
  mock();
  const set = vi
    .spyOn(commands, "devSetCheck")
    .mockImplementation(() => ok(null));
  card(panel(4));
  const needs = await screen.findByRole("textbox", {
    name: "Needs of check 1",
  });
  expect(needs.getAttribute("placeholder")).toBe("sword");
  expect(screen.getByText("Pot")).toBeTruthy();
  fireEvent.change(needs, { target: { value: "hookshot" } });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  const saveButton = within(form).getByRole("button", { name: "Save" });
  expect(saveButton.hasAttribute("disabled")).toBe(true);
  fireEvent.change(
    within(form).getByRole("textbox", { name: "Why: Needs of check 1" }),
    { target: { value: "Fake guide, line 3" } },
  );
  await waitFor(() =>
    expect(
      within(form)
        .getByRole("button", { name: "Save" })
        .hasAttribute("disabled"),
    ).toBe(false),
  );
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(set).toHaveBeenCalledWith(
      HALL,
      "1",
      "a",
      "hookshot",
      "Fake guide, line 3",
      "a",
    ),
  );
});

test("a zone added by name stands at the room's label, and its card opens", async () => {
  mock();
  const add = vi
    .spyOn(commands, "devAddZone")
    .mockImplementation(() => ok("c"));
  card(panel(5));
  const name = await screen.findByRole("textbox", {
    name: "Name of a new zone",
  });
  fireEvent.change(name, { target: { value: "Fake Shelf" } });
  const form = name.closest("form");
  if (!form) throw new Error("no form");
  await waitFor(() =>
    expect(
      within(form)
        .getByRole("button", { name: "Add" })
        .hasAttribute("disabled"),
    ).toBe(false),
  );
  fireEvent.click(within(form).getByRole("button", { name: "Add" }));
  await waitFor(() =>
    expect(useChecks.getState().picked).toBe(
      roomKey({ map: MAP, room: 2, part: "c" }),
    ),
  );
  expect(add).toHaveBeenCalledWith(HALL, "Fake Shelf", [10, 2, 30]);
});

test("a write the writer refuses says why in the card", async () => {
  mock();
  vi.spyOn(commands, "devDeleteZone").mockImplementation(() =>
    Promise.resolve({
      status: "error" as const,
      error: "zone b: a link names it (2b to 2a)",
    }),
  );
  card(panel(6));
  fireEvent.click(
    await screen.findByRole("button", { name: "Delete Fake Ledge" }),
  );
  expect((await screen.findByRole("alert")).textContent).toContain(
    "a link names it",
  );
});

test("in a place not moved, adding waits for the move", async () => {
  mock({
    ...ROOMS,
    rooms: ROOMS.rooms.map((r) => ({ ...r, drawn: false })),
  });
  card(panel(7));
  const add = await screen.findByRole("button", { name: "Add a link" });
  expect(add.hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("Move this place first")).toBeTruthy();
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
  fireEvent.click(
    await screen.findByRole("button", { name: "Outline a zone" }),
  );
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
  fireEvent.click(screen.getByRole("button", { name: "To room 2 Fake Hall" }));
  expect(picked()).toMatch(/#2:a$/);
});

/** The hall with its link to the stair needing `needs`. */
const needing = (needs: string): DevRooms => ({
  ...ROOMS,
  links: ROOMS.links.map((l, i) =>
    i === 0
      ? { ...l, line: { ...l.line, needs }, asks: { chips: [], rest: needs } }
      : l,
  ),
});

test("what's typed in a rule stays when its files change on disk, and an untouched box follows them", async () => {
  mock();
  const store = panel(20);
  card(store);
  const box = () =>
    screen.findByRole<HTMLInputElement>("textbox", {
      name: `Needs of ${LINK}`,
    });
  const why = () =>
    screen.findByRole<HTMLInputElement>("textbox", {
      name: `Why: Needs of ${LINK}`,
    });
  const saved = (version: number, needs: string) => {
    mock(needing(needs));
    act(() => store.setState({ dev: panel(version).getState().dev }));
  };
  await box();
  saved(21, "bow");
  await waitFor(async () => expect((await box()).value).toBe("bow"));
  fireEvent.change(await box(), { target: { value: "bow or hook" } });
  fireEvent.change(await why(), { target: { value: "Fake guide" } });
  const typing = await box();
  saved(22, "hookshot");
  await waitFor(() => expect(commands.devMapRooms).toHaveBeenCalledTimes(3));
  await act(async () => {});
  expect(await box()).toBe(typing);
  expect(typing.value).toBe("bow or hook");
  expect((await why()).value).toBe("Fake guide");
});

test("a rule saved shows as the file has it", async () => {
  mock();
  vi.spyOn(commands, "devChangeLink").mockImplementation(() => ok(null));
  const reload = vi.fn();
  const store = panel(23, reload);
  card(store);
  const needs = await screen.findByRole<HTMLInputElement>("textbox", {
    name: `Needs of ${LINK}`,
  });
  fireEvent.change(needs, { target: { value: "bow  or hookshot" } });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(reload).toHaveBeenCalled());
  mock(needing("bow or hookshot"));
  act(() => store.setState({ dev: panel(24).getState().dev }));
  await waitFor(() =>
    expect(
      screen.getByRole<HTMLInputElement>("textbox", {
        name: `Needs of ${LINK}`,
      }).value,
    ).toBe("bow or hookshot"),
  );
});

test("what's typed in a place not moved stays when its entry moves down the file", async () => {
  const today = (line: number): DevRooms => ({
    rooms: ROOMS.rooms.map((r) => ({ ...r, drawn: false })),
    links: ROOMS.links.map((l) => ({
      ...l,
      line: { ...l.line, at: { ...l.line.at, line } },
    })),
  });
  mock(today(1));
  const store = panel(30);
  card(store, "a");
  const boxes = () =>
    screen.findAllByRole<HTMLInputElement>("textbox", {
      name: "Needs of the link",
    });
  const [box] = await boxes();
  if (!box) throw new Error("no way in");
  fireEvent.change(box, { target: { value: "bow or hook" } });
  mock(today(9));
  act(() => store.setState({ dev: panel(31).getState().dev }));
  await waitFor(() => expect(commands.devMapRooms).toHaveBeenCalledTimes(2));
  await act(async () => {});
  expect((await boxes())[0]?.value).toBe("bow or hook");
});

/** The box of the name of the part a card shows. */
const nameBox = () =>
  screen.findByRole<HTMLInputElement>("textbox", {
    name: /^Name of this (room|zone)$/,
  });

test("a part named in its file shows the name", async () => {
  mock();
  const store = panel(40);
  card(store);
  expect((await nameBox()).value).toBe("");
  const [hall, ...others] = ROOMS.rooms;
  if (!hall) throw new Error("no hall");
  mock({
    ...ROOMS,
    rooms: [{ ...hall, part_name: "Fake Nave" }, ...others],
  });
  act(() => store.setState({ dev: panel(41).getState().dev }));
  await waitFor(async () => expect((await nameBox()).value).toBe("Fake Nave"));
});

test("a name typed for one part isn't carried to the next", async () => {
  mock();
  const store = panel(42);
  const { rerender } = card(store);
  fireEvent.change(await nameBox(), { target: { value: "Fake Nave" } });
  rerender(shown(store, "b"));
  expect((await nameBox()).value).toBe("Fake Ledge");
});
