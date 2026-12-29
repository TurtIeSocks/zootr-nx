import { render } from "@testing-library/react";
import { vi } from "vitest";
import type { StoreApi } from "zustand";
import {
  commands,
  type DevRoom,
  type DevRooms,
  type LinkLine,
  type RoomOutlines,
} from "@/bindings";
import type { DevView } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import {
  createPanel,
  type Panel,
  PanelContext,
} from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { partPick } from "@/features/map-view/rooms-data";
import { row } from "@/routes/checks/fixture";
import { useShell } from "@/stores/shell";

export const ok = <T,>(data: T) =>
  Promise.resolve({ status: "ok" as const, data });

export const MAP = "FakeKeep_Child";
export const HALL = "dungeons/fake-keep/room-02-fake-hall";
const STAIR = "dungeons/fake-keep/room-03-fake-stair";

export const part = (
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
  heights: [],
  measured: false,
  height: null,
  stays: false,
  both_ages: null,
  ...patch,
});

export const link = (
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
  both_ages: null,
  ends: null,
  asks: { chips: [], rest: needs },
  names: [],
});

/** The hall, its ledge zone `b`, and the stair beyond: a pair of walks
 * between hall and stair, and a drop off the ledge. */
export const ROOMS: DevRooms = {
  rooms: [
    part(2, "a", HALL, {
      checks: ["1"],
      rules: [
        {
          hash: "1",
          needs: "",
          why: "",
          guess: false,
          fetched: false,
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
      exits: [{ hash: 5, name: "To the fake field", to: null }],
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
  exits: [],
  landmarks: [],
};

/** A panel in dev mode, its logic at `version`: each test its own. */
export function panel(version: number, reload = vi.fn()): StoreApi<Panel> {
  const dev: DevView = {
    on: true,
    undealt: new Set(),
    pinned: new Set(),
    logic: { disk: true, error: null, rules: {}, version },
    reload,
  };
  return createPanel({
    dev,
    state: state({ areas: [keep()] }),
    level: { area: "FakeKeep", age: 0, floor: "1F" },
    all: [row("1", "Fake Keep", "Pot")],
  });
}

export const mock = (rooms = ROOMS) => {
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

export const shown = (store: StoreApi<Panel>, part: string) => (
  <PanelContext value={store}>
    <RoomCard pick={partPick({ map: MAP, room: 2, part })} onClose={() => {}} />
  </PanelContext>
);

export const card = (store: StoreApi<Panel>, part = "a") =>
  render(shown(store, part));

/** Every section of the card open. */
export const unfolded = () =>
  useShell.setPath("pages.cardFolds", {
    zones: true,
    checks: true,
    switches: true,
    links: true,
    exits: true,
    places: true,
    pieces: true,
  });
