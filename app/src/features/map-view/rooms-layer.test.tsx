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
import type { StoreApi } from "zustand";
import {
  commands,
  type DevRooms,
  type Landmark,
  type LinkLine,
  type RoomOutlines,
  type RuleLine,
} from "@/bindings";
import { CheckPin } from "@/features/map-view/check-pin";
import { DerivedPieces } from "@/features/map-view/derived-pieces";
import type { DevView } from "@/features/map-view/dev-view";
import { field, keep, state } from "@/features/map-view/fixture";
import { FlatCards } from "@/features/map-view/flat-cards";
import { showGuess } from "@/features/map-view/guesses";
import { MarkCard } from "@/features/map-view/mark-card";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import {
  createPanel,
  type Panel,
  PanelContext,
} from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { Rooms } from "@/features/map-view/rooms";
import { partPick } from "@/features/map-view/rooms-data";
import { SelectionCard } from "@/features/map-view/selection-card";
import { SpreadScope } from "@/features/map-view/spread-scope";
import { xz } from "@/lib/map/levels";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { standsAt } from "@/test/stands-at";

beforeEach(() =>
  useShell.setPath("pages.cardFolds", { checks: true, links: true }),
);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useShell.setPath("pages.cardFolds", undefined);
  useUi.setState({
    mapLinks: false,
    mapDerived: false,
    mapDoors: false,
    mapLandmarks: false,
    mapPinSize: 1,
  });
  useChecks.setState({ picked: null });
});

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const MAP = "FakeField_Child";
const LEAF = "areas/fake-field";

const line = (needs: string, patch: Partial<RuleLine> = {}): RuleLine => ({
  what: "link from part a by walk",
  needs,
  why: "",
  evidence: [],
  guess: false,
  yours: false,
  at: { path: `${LEAF}/links.derived.toml`, line: 4 },
  ...patch,
});

/** The field's main part and its ledge, `t`, which holds two pots: a
 * walk up that needs bombs, and a drop back down. */
const ROOMS: DevRooms = {
  rooms: [
    {
      room: 0,
      part: "a",
      leaf: LEAF,
      name: "Fake Field",
      part_name: null,
      checks: ["1"],
      keys: [],
      live: true,
      place: "fake-field",
      drawn: false,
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
    },
    {
      room: 0,
      part: "t",
      leaf: LEAF,
      name: "Fake Field",
      part_name: "Fake Ledge",
      checks: ["2", "3"],
      keys: [],
      live: true,
      place: "fake-field",
      drawn: false,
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
    },
  ],
  links: [
    {
      line: line("bombs"),
      leaf: LEAF,
      from_room: 0,
      from: "a",
      to: 0,
      to_part: "t",
      via: "walk",
      off: false,
      both_ages: null,
      ends: null,
      asks: { chips: [], rest: "bombs" },
      names: [],
    },
    {
      line: line("always"),
      leaf: LEAF,
      from_room: 0,
      from: "t",
      to: 0,
      to_part: "a",
      via: "drop",
      off: false,
      both_ages: null,
      ends: null,
      asks: { chips: [], rest: "always" },
      names: [],
    },
  ],
};

const OUTLINES: RoomOutlines = {
  shapes: [
    {
      room: 0,
      part: "a",
      floor: null,
      rings: [
        [
          [0, 0],
          [50, 0],
          [50, 50],
        ],
      ],
      label: [20, 0, 20],
      drawn: false,
    },
    {
      room: 0,
      part: "t",
      floor: null,
      rings: [
        [
          [60, 0],
          [90, 0],
          [90, 50],
        ],
      ],
      label: [80, 0, 20],
      drawn: false,
    },
    // Off the field's frame: another area's on a shared map.
    {
      room: 0,
      part: "b",
      floor: null,
      rings: [
        [
          [500, 0],
          [510, 0],
          [510, 5],
        ],
      ],
      label: [505, 0, 2],
      drawn: false,
    },
  ],
  doors: [],
  switches: [],
  exits: [],
  landmarks: [
    {
      id: "11",
      sort: "obstacle",
      name: "FakeCrack",
      needs: "smash",
      at: [55, 0, 20],
      floor: null,
      links: [{ from: "0", to: "0t", via: "walk", needs: "smash" }],
    },
    // The Doors layer's, not this one's.
    {
      id: "7",
      sort: "door",
      name: "small-key door",
      needs: "lock:7",
      at: [40, 0, 30],
      floor: null,
      links: [],
    },
    // Off the field's frame.
    {
      id: "12",
      sort: "climb",
      name: "FakeIvy",
      needs: "climb",
      at: [505, 0, 2],
      floor: null,
      links: [],
    },
  ],
};

/** A panel in dev mode on the field, its logic at `version`: each test
 * its own, so the loads it keeps don't carry over. */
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
    level: { area: "FakeField", age: 0, floor: null },
    all: [
      row("1", "Fake Field", "Chest"),
      row("2", "Fake Field", "Pot 1"),
      row("3", "Fake Field", "Pot 2"),
    ],
  });
}

/** Saves the field `input` is in. */
const save = (input: HTMLElement) => {
  const form = input.closest("form");
  if (!form) throw new Error("no form round the field");
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
};

const mock = () => {
  vi.spyOn(commands, "devMapRooms").mockImplementation(() => ok(ROOMS));
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() => ok(OUTLINES));
};

/** The text of the card `mark` opens on hover, once the hover has waited:
 * its blocks, each line on its own. */
async function hoverCard(store: StoreApi<Panel>, mark: Element | null) {
  if (!mark) throw new Error("no mark to hover");
  const pin = mark.getAttribute("data-pin") ?? "";
  fireEvent.pointerEnter(mark);
  await waitFor(() => expect(store.getState().hover).toBe(pin));
  const card = render(
    <PanelContext value={store}>
      <FlatCards value>
        <MarkCard hash={pin} box={{ current: null }} onClose={() => {}} />
      </FlatCards>
    </PanelContext>,
  );
  const section = await card.findByRole("region");
  return [...section.querySelectorAll("p")]
    .map((p) => p.textContent)
    .join("\n");
}

/** The field's map in dev mode, `children` drawn on it. */
const drawn = (version: number, children: React.ReactNode) =>
  render(
    <PanelContext value={panel(version)}>
      <svg>
        <title>map</title>
        {children}
      </svg>
    </PanelContext>,
  ).container;

const FIELD = {
  area: field(),
  level: { area: "FakeField", age: 0, floor: null },
  frame: [0, 0, 100, 72],
  r: 1,
  onLevel: () => {},
} satisfies React.ComponentProps<typeof Rooms>;

test("a click on a link while the guesses are listed shows it, and fades the rest", async () => {
  mock();
  const [walk, drop] = ROOMS.links as [LinkLine, LinkLine];
  vi.spyOn(commands, "devMapRooms").mockImplementation(() =>
    ok({
      rooms: ROOMS.rooms.map((r) => ({ ...r, drawn: true })),
      links: [{ ...walk, line: { ...walk.line, guess: true } }, drop],
    }),
  );
  useUi.setState({ mapDerived: true });
  drawn(51, <Rooms {...FIELD} />);
  const up = await screen.findByRole("button", { name: /to Fake Ledge$/ });
  const down = screen.getByRole("button", { name: /from Fake Ledge/ });
  act(() => showGuess(MAP));
  expect(up.getAttribute("opacity")).toBe("0.9");
  fireEvent.click(up);
  expect(useChecks.getState().picked).toBe(`guesses:${MAP}#0:a>0:t:walk`);
  expect(up.getAttribute("opacity")).toBe("1");
  expect(down.getAttribute("opacity")).toBe("0.15");
});

test("a click on a link opens the card of the part it leads to, and an open part's links stand out", async () => {
  mock();
  useUi.setState({ mapDerived: true });
  const map = drawn(1, <Rooms {...FIELD} />);
  await waitFor(() =>
    expect(map.querySelectorAll("[data-room-links] [data-via]")).toHaveLength(
      2,
    ),
  );
  expect(
    map.querySelector('[data-via="walk"]')?.getAttribute("stroke-dasharray"),
  ).not.toBeNull();
  act(() => useChecks.setPath("picked", `room:${MAP}#0:a`));
  const up = screen.getByRole("button", { name: /to Fake Ledge$/ });
  expect(up.getAttribute("opacity")).toBe("1");
  fireEvent.click(up);
  expect(useChecks.getState().picked).toBe(`room:${MAP}#0:t`);
});

test("a link of yours draws on the Links layer, a derived one on the Derived", async () => {
  const [up, down] = ROOMS.links;
  if (!up || !down) throw new Error("no links");
  const at = { path: `${LEAF}/links.drawn.toml`, line: 1 };
  vi.spyOn(commands, "devMapRooms").mockImplementation(() =>
    ok({
      ...ROOMS,
      links: [
        { ...up, line: { ...up.line, at } },
        { ...down, line: { ...down.line, guess: true, at } },
      ],
    }),
  );
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() => ok(OUTLINES));
  useUi.setState({ mapLinks: true });
  const map = drawn(43, <Rooms {...FIELD} />);
  const vias = () =>
    [...map.querySelectorAll("[data-room-links] [data-via]")].map((p) =>
      p.getAttribute("data-via"),
    );
  await waitFor(() => expect(vias()).toEqual(["walk"]));
  act(() => useUi.setState({ mapDerived: true }));
  expect(vias()).toEqual(["walk", "drop"]);
  act(() => useUi.setState({ mapLinks: false }));
  expect(vias()).toEqual(["drop"]);
});

test("derived pieces draw only while their box is on, and take no clicks", async () => {
  mock();
  const map = drawn(1, <DerivedPieces {...FIELD} />);
  expect(map.querySelector("[data-derived-pieces]")).toBeNull();
  act(() => useUi.setState({ mapDerived: true }));
  // The third is off the area's frame.
  await waitFor(() =>
    expect(map.querySelectorAll("[data-piece]")).toHaveLength(2),
  );
  const layer = map.querySelector("[data-derived-pieces]");
  expect(layer?.getAttribute("class")).toContain("pointer-events-none");
  expect(layer?.querySelector("[class*=pointer-events-auto]")).toBeNull();
  expect(within(layer as HTMLElement).queryByRole("button")).toBeNull();
  const ledge = map.querySelector('[data-piece="0:t"]');
  if (!ledge) throw new Error("no ledge");
  fireEvent.click(ledge);
  expect(useChecks.getState().picked).toBeNull();
});

test("a zone with an outline isn't a derived piece", async () => {
  vi.spyOn(commands, "devMapRooms").mockImplementation(() => ok(ROOMS));
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() =>
    ok({
      ...OUTLINES,
      shapes: OUTLINES.shapes.map((s) => ({ ...s, drawn: s.part === "t" })),
    }),
  );
  useUi.setState({ mapDerived: true });
  const map = drawn(41, <DerivedPieces {...FIELD} />);
  await waitFor(() =>
    expect(map.querySelectorAll("[data-piece]")).toHaveLength(1),
  );
  expect(map.querySelector('[data-piece="0:t"]')).toBeNull();
});

test("a zone with an outline draws on the Zones layer, and its floor and its name each open its card", async () => {
  const [main, ledge] = ROOMS.rooms;
  if (!main || !ledge) throw new Error("no rooms");
  vi.spyOn(commands, "devMapRooms").mockImplementation(() =>
    ok({
      ...ROOMS,
      rooms: [
        main,
        {
          ...ledge,
          floor: "1F",
          label: [80, 20],
          outline: [
            [
              [60, 0],
              [90, 0],
              [90, 50],
            ],
          ],
        },
      ],
    }),
  );
  const map = drawn(42, <OutlinedZones {...FIELD} />);
  const name = await screen.findByRole("button", { name: "Zone Fake Ledge" });
  expect(name.textContent).toBe("Fake Ledge · 2");
  expect(map.querySelectorAll("[data-zone]")).toHaveLength(1);
  act(() => useUi.setState({ mapZones: false }));
  expect(map.querySelectorAll("[data-zone]")).toHaveLength(0);
  act(() => useUi.setState({ mapZones: true }));
  await screen.findByRole("button", { name: "Zone Fake Ledge" });
  const floor = map.querySelector('[data-zone="0:t"]');
  if (!floor) throw new Error("no floor");
  fireEvent.click(floor);
  expect(useChecks.getState().picked).toBe(`room:${MAP}#0:t`);
  act(() => useChecks.setState({ picked: null }));
  fireEvent.click(screen.getByRole("button", { name: "Zone Fake Ledge" }));
  expect(useChecks.getState().picked).toBe(`room:${MAP}#0:t`);
});

test("two ways between one pair of parts draw one arrow, both in its card", async () => {
  const jump = {
    ...(ROOMS.links[0] as DevRooms["links"][number]),
    line: line("hover-boots", { what: "link from part a by jump" }),
    via: "jump",
  };
  vi.spyOn(commands, "devMapRooms").mockImplementation(() =>
    ok({ ...ROOMS, links: [...ROOMS.links, jump] }),
  );
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() => ok(OUTLINES));
  useUi.setState({ mapDerived: true });
  const store = panel(4);
  const { container } = render(
    <PanelContext value={store}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
          onLevel={() => {}}
        />
      </svg>
    </PanelContext>,
  );
  await waitFor(() =>
    expect(
      container.querySelectorAll("[data-room-links] [data-via]"),
    ).toHaveLength(2),
  );
  const card = await hoverCard(
    store,
    container.querySelector('[data-ways="2"]'),
  );
  expect(card).toContain("by jump");
  expect(card).toContain("by walk");
});

test("the landmarks are a layer of their own, each with the links through it", async () => {
  mock();
  useUi.setState({ mapLandmarks: true });
  const store = panel(5);
  const { container } = render(
    <PanelContext value={store}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
          onLevel={() => {}}
        />
      </svg>
    </PanelContext>,
  );
  await waitFor(() =>
    expect(container.querySelectorAll("[data-landmark]")).toHaveLength(1),
  );
  const crack = container.querySelector("[data-landmark='obstacle']");
  expect(crack?.querySelector("[data-glyph='💥']")).toBeTruthy();
  expect(await hoverCard(store, crack)).toBe(
    "FakeCrack: smash\n0 > 0t by walk: smash",
  );
  expect(container.querySelector("[data-via]")).toBeNull();
});

test("a bomb flower and a rock that ask alike read apart", async () => {
  const like = (id: string, name: string, x: number): Landmark => ({
    id,
    sort: "obstacle",
    name,
    needs: "goron-bracelet",
    at: [x, 0, 20],
    floor: null,
    links: [],
  });
  vi.spyOn(commands, "devMapRooms").mockImplementation(() => ok(ROOMS));
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() =>
    ok({
      ...OUTLINES,
      landmarks: [
        like("21", "FakeBombFlower", 30),
        like("22", "FakeLiftRock", 70),
      ],
    }),
  );
  useUi.setState({ mapLandmarks: true });
  const { container } = render(
    <PanelContext value={panel(9)}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
          onLevel={() => {}}
        />
      </svg>
    </PanelContext>,
  );
  await waitFor(() =>
    expect(container.querySelectorAll("[data-landmark]")).toHaveLength(2),
  );
  const marks = [...container.querySelectorAll("[data-glyph]")].map((m) =>
    m.getAttribute("data-glyph"),
  );
  expect(marks).toContain("💣");
  expect(marks).toContain("🪨");
});

test("a landmark is as big as a check's pin, and grows with its own size setting", async () => {
  mock();
  useUi.setState({ mapLandmarks: true });
  const { container } = render(
    <PanelContext value={panel(6)}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
          onLevel={() => {}}
        />
      </svg>
    </PanelContext>,
  );
  const mark = () =>
    container
      .querySelector("[data-landmark='obstacle'] circle")
      ?.getAttribute("r");
  await waitFor(() => expect(mark()).toBe("1"));
  act(() => useUi.setState({ mapPinSize: 2 }));
  expect(mark()).toBe("1");
  act(() => useUi.setState({ mapRoomSize: 2 }));
  expect(mark()).toBe("2");
});

test("the layer stays off until its box is ticked", () => {
  mock();
  const { container } = render(
    <PanelContext value={panel(2)}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
          onLevel={() => {}}
        />
      </svg>
    </PanelContext>,
  );
  expect(container.querySelector("[data-rooms]")).toBeNull();
});

test("a part's card saves a way in's need and reads the logic again", async () => {
  mock();
  const set = vi
    .spyOn(commands, "devSetLink")
    .mockImplementation(() => ok(null));
  const reload = vi.fn();
  render(
    <PanelContext value={panel(3, reload)}>
      <RoomCard
        pick={partPick({ map: MAP, room: 0, part: "t" })}
        onClose={() => {}}
      />
    </PanelContext>,
  );
  const needs = await screen.findByRole("textbox", {
    name: "Needs of the link from part a by walk",
  });
  fireEvent.change(needs, { target: { value: "bombs or hammer" } });
  save(needs);
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(set).toHaveBeenCalledWith(
    LEAF,
    "a",
    0,
    "t",
    "walk",
    "bombs or hammer",
  );
  expect(screen.getByText("to 0 by drop")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Pot 1" }));
  expect(useChecks.getState().picked).toBe("2");
});

test("Select all here selects the part's checks, and the card writes to them", async () => {
  mock();
  const write = vi
    .spyOn(commands, "devSetChecks")
    .mockImplementation(() => ok(null));
  const store = panel(4);
  render(
    <PanelContext value={store}>
      <RoomCard
        pick={partPick({ map: MAP, room: 0, part: "t" })}
        onClose={() => {}}
      />
      <SelectionCard />
    </PanelContext>,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Select all here" }),
  );
  expect([...store.getState().selected]).toEqual(["2", "3"]);
  fireEvent.change(
    screen.getByRole("textbox", { name: "Needs of every selected check" }),
    {
      target: { value: "hookshot" },
    },
  );
  fireEvent.click(await screen.findByRole("button", { name: "Write to 2" }));
  await waitFor(() => expect(store.getState().selected.size).toBe(0));
  expect(write).toHaveBeenCalledWith(
    [
      { leaf: LEAF, hash: "2" },
      { leaf: LEAF, hash: "3" },
    ],
    "hookshot",
    "",
    null,
  );
});

test("a shift click selects a pin in dev mode, and a click picks it", () => {
  const store = panel(5);
  const onPick = vi.fn();
  render(
    <PanelContext value={store}>
      <svg>
        <title>pin</title>
        <CheckPin
          row={row("2", "Fake Field", "Pot 1")}
          r={1}
          picked={false}
          onPick={onPick}
        />
      </svg>
    </PanelContext>,
  );
  const pin = screen.getByRole("button");
  fireEvent.click(pin, { shiftKey: true });
  expect(store.getState().selected.has("2")).toBe(true);
  expect(onPick).not.toHaveBeenCalled();
  fireEvent.click(pin, { shiftKey: true });
  expect(store.getState().selected.has("2")).toBe(false);
  fireEvent.click(pin);
  expect(onPick).toHaveBeenCalled();
});

test("a part's card names the part", async () => {
  mock();
  const name = vi
    .spyOn(commands, "devSetPartName")
    .mockImplementation(() => ok(null));
  const reload = vi.fn();
  render(
    <PanelContext value={panel(6, reload)}>
      <RoomCard
        pick={partPick({ map: MAP, room: 0, part: "t" })}
        onClose={() => {}}
      />
    </PanelContext>,
  );
  expect(await screen.findByText("Fake Ledge (child)")).toBeTruthy();
  fireEvent.change(
    screen.getByRole("textbox", { name: "Name of this piece" }),
    {
      target: { value: "Fake Shelf" },
    },
  );
  save(screen.getByRole("textbox", { name: "Name of this piece" }));
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(name).toHaveBeenCalledWith(LEAF, "t", "Fake Shelf");
});

test("a door and a landmark that cover each other spread apart", async () => {
  const at = { area: "FakeKeep", age: 0, floor: "1F" } as const;
  const [first] = OUTLINES.landmarks;
  if (!first) throw new Error("no landmark");
  vi.spyOn(commands, "devMapRooms").mockImplementation(() => ok(ROOMS));
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() =>
    ok({
      ...OUTLINES,
      doors: [
        {
          id: "7",
          at: [40, 0, 30],
          floor: "1F",
          sides: null,
          lock: null,
          boss: false,
          into: [],
        },
      ],
      landmarks: [{ ...first, floor: "1F" }],
    }),
  );
  useUi.setState({ mapLandmarks: true, mapDoors: true });
  const frame: [number, number, number, number] = [0, 0, 100, 72];
  // At this radius the door (40, 30) and the crack (55, 20) overlap.
  const { container } = render(
    <PanelContext value={panel(8)}>
      <svg>
        <title>map</title>
        <SpreadScope
          shown={[]}
          said={[]}
          place={xz}
          r={20}
          area={keep()}
          level={at}
          frame={frame}
        >
          <Rooms
            area={keep()}
            level={at}
            frame={frame}
            r={20}
            onLevel={() => {}}
          />
        </SpreadScope>
      </svg>
    </PanelContext>,
  );
  const crack = () => {
    const mark = container.querySelector("[data-landmark='obstacle']");
    return mark && standsAt(mark)?.[0];
  };
  await waitFor(() => expect(crack()).toBeTruthy());
  await waitFor(() => expect(crack()).not.toBe("55"));
});
