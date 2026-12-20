import {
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
import type { DevView } from "@/features/map-view/dev-view";
import { state } from "@/features/map-view/fixture";
import { FlatCards } from "@/features/map-view/flat-cards";
import {
  createPanel,
  type Panel,
  PanelContext,
} from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { roomKey } from "@/features/map-view/rooms-data";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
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
});

/** The hall, its ledge zone `b`, and the stair beyond: a pair of walks
 * between hall and stair, and a drop off the ledge. */
const ROOMS: DevRooms = {
  rooms: [
    part(2, "a", HALL, {
      checks: ["1"],
      rules: [{ hash: "1", needs: "", why: "", guess: false, kind: "sword" }],
      switches: [
        {
          hash: 77,
          name: "switch:fake-gate",
          needs: "bombs",
          why: "",
          guess: true,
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
  shapes: [{ room: 2, part: "a", floor: "1F", rings: [], label: [10, 2, 30] }],
  doors: [],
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

const card = (store: StoreApi<Panel>, part = "a") =>
  render(
    <PanelContext value={store}>
      <FlatCards value>
        <RoomCard
          at={{ map: MAP, room: 2, part }}
          anchor={null}
          onClose={() => {}}
        />
      </FlatCards>
    </PanelContext>,
  );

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
    "hookshot",
    "",
    null,
    null,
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
