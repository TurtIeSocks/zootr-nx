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
  type DevRooms,
  type Landmark,
  type RoomOutlines,
  type RuleLine,
} from "@/bindings";
import { CheckPin } from "@/features/map-view/check-pin";
import type { DevView } from "@/features/map-view/dev-view";
import { field, state } from "@/features/map-view/fixture";
import { FlatCards } from "@/features/map-view/flat-cards";
import { MarkCard } from "@/features/map-view/mark-card";
import {
  createPanel,
  type Panel,
  PanelContext,
} from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { Rooms } from "@/features/map-view/rooms";
import { SelectionCard } from "@/features/map-view/selection-card";
import { SpreadScope } from "@/features/map-view/spread-scope";
import { xz } from "@/lib/map/levels";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useUi.setState({
    mapRooms: false,
    mapKeyDoors: false,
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
    },
  ],
  doors: [
    {
      id: "7",
      at: [40, 0, 30],
      floor: null,
      into: [
        { part: "0", keys: [] },
        { part: "0t", keys: [2, 3] },
      ],
    },
  ],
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
    // The Key doors layer's, not this one's.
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

test("the layer outlines each part in the area's frame, named, and its links", async () => {
  mock();
  useUi.setState({ mapRooms: true });
  const { container } = render(
    <PanelContext value={panel(1)}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
        />
      </svg>
    </PanelContext>,
  );
  await screen.findByRole("button", { name: "Part 0t, Fake Ledge" });
  expect(container.querySelectorAll("[data-part]")).toHaveLength(2);
  await waitFor(() =>
    expect(
      container.querySelectorAll("[data-room-links] [data-via]"),
    ).toHaveLength(2),
  );
  const up = container.querySelector('[data-via="walk"]');
  expect(up?.getAttribute("stroke-dasharray")).not.toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Part 0t, Fake Ledge" }));
  expect(useChecks.getState().picked).toBe(`room:${MAP}#0:t`);
});

test("a click on a part's floor or on a link opens a card, and its links stand out", async () => {
  mock();
  useUi.setState({ mapRooms: true });
  const { container } = render(
    <PanelContext value={panel(1)}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
        />
      </svg>
    </PanelContext>,
  );
  await screen.findByRole("button", { name: "Part 0t, Fake Ledge" });
  const floor = container.querySelector('[data-part="0:a"]');
  if (!floor) throw new Error("no floor for part a");
  fireEvent.click(floor);
  expect(useChecks.getState().picked).toBe(`room:${MAP}#0:a`);
  const up = await screen.findByRole("button", { name: /to 0t$/ });
  expect(up.getAttribute("opacity")).toBe("1");
  fireEvent.click(up);
  expect(useChecks.getState().picked).toBe(`room:${MAP}#0:t`);
});

test("the key doors are a layer of their own, each with the keys past it", async () => {
  mock();
  useUi.setState({ mapKeyDoors: true });
  const store = panel(1);
  const { container } = render(
    <PanelContext value={store}>
      <svg>
        <title>map</title>
        <Rooms
          area={field()}
          level={{ area: "FakeField", age: 0, floor: null }}
          frame={[0, 0, 100, 72]}
          r={1}
        />
      </svg>
    </PanelContext>,
  );
  await waitFor(() =>
    expect(
      container.querySelector("[data-door='7'] [data-keys]")?.textContent,
    ).toBe("🔑2–3"),
  );
  expect(
    await hoverCard(store, container.querySelector("[data-door='7']")),
  ).toBe("Small-key door\ninto 0: no key asked\ninto 0t: 2–3 keys");
  expect(container.querySelector("[data-part]")).toBeNull();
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
  useUi.setState({ mapRooms: true });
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
  expect(container.querySelector("[data-part]")).toBeNull();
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
      <FlatCards value>
        <RoomCard
          at={{ map: MAP, room: 0, part: "t" }}
          anchor={null}
          onClose={() => {}}
        />
      </FlatCards>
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
      <FlatCards value>
        <RoomCard
          at={{ map: MAP, room: 0, part: "t" }}
          anchor={null}
          onClose={() => {}}
        />
      </FlatCards>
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
          x={0}
          z={0}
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
      <FlatCards value>
        <RoomCard
          at={{ map: MAP, room: 0, part: "t" }}
          anchor={null}
          onClose={() => {}}
        />
      </FlatCards>
    </PanelContext>,
  );
  expect(await screen.findByText("Part 0t · Fake Ledge")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox", { name: "Name of this part" }), {
    target: { value: "Fake Shelf" },
  });
  save(screen.getByRole("textbox", { name: "Name of this part" }));
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(name).toHaveBeenCalledWith(LEAF, "t", "Fake Shelf");
});

test("a key door and a landmark that cover each other spread apart", async () => {
  mock();
  useUi.setState({ mapLandmarks: true, mapKeyDoors: true });
  const level = { area: "FakeField", age: 0, floor: null } as const;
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
          area={field()}
          level={level}
          frame={frame}
        >
          <Rooms area={field()} level={level} frame={frame} r={20} />
        </SpreadScope>
      </svg>
    </PanelContext>,
  );
  const crack = () =>
    container
      .querySelector("[data-landmark='obstacle'] circle")
      ?.getAttribute("cx");
  await waitFor(() => expect(crack()).toBeTruthy());
  await waitFor(() => expect(crack()).not.toBe("55"));
});
