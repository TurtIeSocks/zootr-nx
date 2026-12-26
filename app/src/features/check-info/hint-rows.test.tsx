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
import type {
  ChecksEvent,
  ChecksState,
  Elsewhere,
  RoomHintsEvent,
  Stone,
  StoneReadEvent,
} from "@/bindings";
import { Checks } from "@/routes/checks/checks";
import { row } from "@/routes/checks/fixture";
import { init, load } from "@/stores/checks";
import { virtual } from "@/test/virtual";

/** A stone for tests, unread unless `hint` says what it reads, read by a
 * click unless `game`. */
const stone = (
  name: string,
  map: string,
  hint: Stone["hint"] = null,
  game = false,
): Stone => ({ name, map, read: hint !== null, game, hint });

const hookshot = {
  area: "Kokiri Forest",
  folder: "Kokiri Forest",
  place: "",
  item: "Hookshot",
  hash: "1",
  way: null,
};

const fresh = (): ChecksState => ({
  id: 7,
  rows: [
    row("1", "Kokiri Forest", "Front left"),
    row("2", "Kokiri Forest", "Back left"),
  ],
  doors: [],
  start: [],
  stones: [
    stone("FakeStone_02", "Lost Woods", hookshot),
    stone("FakeStone_01", "Fake Hill"),
  ],
  elsewhere: [],
  unreached: [[], []],
});

const backend = vi.hoisted(() => ({
  state: undefined as unknown as ChecksState,
  listener: undefined as ((e: { payload: ChecksEvent }) => void) | undefined,
  hints: undefined as ((e: { payload: RoomHintsEvent }) => void) | undefined,
  stoneRead: undefined as
    | ((e: { payload: StoneReadEvent }) => void)
    | undefined,
}));
backend.state = fresh();

const checksReadStone = vi.hoisted(() =>
  vi.fn((_id: number, _name: string, read: boolean) =>
    Promise.resolve({
      status: "ok",
      data: read
        ? {
            area: "Fake Hill",
            folder: "FakeHill",
            place: "",
            item: "Bow",
            hash: null,
            way: null,
          }
        : null,
    }),
  ),
);

vi.mock("@/bindings", () => ({
  events: {
    checksEvent: {
      listen: (cb: (e: { payload: ChecksEvent }) => void) => {
        backend.listener = cb;
        return Promise.resolve(() => {});
      },
    },
    knownEvent: { listen: () => Promise.resolve(() => {}) },
    markEvent: { listen: () => Promise.resolve(() => {}) },
    doorsEvent: { listen: () => Promise.resolve(() => {}) },
    standingEvent: { listen: () => Promise.resolve(() => {}) },
    roomHintsEvent: {
      listen: (cb: (e: { payload: RoomHintsEvent }) => void) => {
        backend.hints = cb;
        return Promise.resolve(() => {});
      },
    },
    stoneReadEvent: {
      listen: (cb: (e: { payload: StoneReadEvent }) => void) => {
        backend.stoneRead = cb;
        return Promise.resolve(() => {});
      },
    },
  },
  commands: {
    checksState: () => Promise.resolve({ status: "ok", data: backend.state }),
    checksReadStone: (id: number, name: string, read: boolean) =>
      checksReadStone(id, name, read),
  },
}));

afterEach(() => {
  cleanup();
  backend.state = fresh();
  checksReadStone.mockClear();
});

async function show() {
  await act(async () => {
    await init();
    await load();
  });
  render(<Checks />, virtual);
  await screen.findAllByText("Kokiri Forest");
}

test("the stones fold under their count, and reading one shows its hint", async () => {
  await show();
  const heading = screen.getByRole("button", { name: "Gossip stones" });
  // The stones' count wears the areas' bar.
  expect(screen.getByText("1/2")).toBeTruthy();
  expect(heading.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByText("Fake Hill")).toBeNull();
  fireEvent.click(heading);
  // By where each stands.
  const rows = screen
    .getAllByRole("row")
    .map((r) => r.textContent ?? "")
    .filter((t) => t.includes("Fake Hill") || t.includes("Lost Woods"));
  expect(rows[0]).toContain("Read it");
  expect(rows[1]).toContain("Kokiri Forest hides Hookshot");
  fireEvent.click(screen.getByRole("button", { name: "Read it" }));
  await waitFor(() =>
    expect(checksReadStone).toHaveBeenCalledWith(7, "FakeStone_01", true),
  );
  expect(await screen.findByText("Fake Hill hides Bow")).toBeTruthy();
  expect(screen.getByText("2/2")).toBeTruthy();
  // Fake Hill's row comes first.
  const [first] = screen.getAllByRole("button", { name: "Mark unread" });
  fireEvent.click(first as HTMLElement);
  await waitFor(() =>
    expect(checksReadStone).toHaveBeenCalledWith(7, "FakeStone_01", false),
  );
  expect(await screen.findByRole("button", { name: "Read it" })).toBeTruthy();
});

test("a stone read in the game shows its hint at once, and can't be unread", async () => {
  backend.state = {
    ...fresh(),
    stones: [
      stone("FakeStone_02", "Lost Woods", hookshot, true),
      stone("FakeStone_01", "Fake Hill"),
    ],
  };
  await show();
  fireEvent.click(screen.getByRole("button", { name: "Gossip stones" }));
  expect(screen.getByText("Read in the game")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Mark unread" })).toBeNull();
  act(() =>
    backend.stoneRead?.({
      payload: {
        seed: 7,
        name: "FakeStone_01",
        hint: {
          area: "Fake Hill",
          folder: "FakeHill",
          place: "",
          item: "Bow",
          hash: null,
          way: null,
        },
      },
    }),
  );
  expect(screen.getByText("Fake Hill hides Bow")).toBeTruthy();
  expect(screen.getByText("2/2")).toBeTruthy();
  expect(screen.getAllByText("Read in the game")).toHaveLength(2);
  expect(screen.queryByRole("button", { name: "Read it" })).toBeNull();
  expect(checksReadStone).not.toHaveBeenCalled();
});

test("a read hint marks its area, struck through once its spot is checked", async () => {
  await show();
  const pill = screen.getByText("Hinted: Hookshot");
  expect(pill.className).not.toContain("line-through");
  // An unread stone's hint is never on the page.
  expect(screen.queryByText(/Bow/)).toBeNull();
  act(() =>
    backend.listener?.({
      payload: { seed: 7, hash: "1", checked: true, by: null, ticked: 9 },
    }),
  );
  expect(screen.getByText("Hinted: Hookshot").className).toContain(
    "line-through",
  );
});

test("a barren hint marks the heading its area's checks are under", async () => {
  const lake = { ...hookshot, area: "Fake Lake", item: "", hash: null };
  backend.state = {
    ...fresh(),
    stones: [stone("FakeStone_01", "Fake Hill", lake)],
  };
  await show();
  expect(screen.getByText("Barren: Fake Lake")).toBeTruthy();
});

test("a seed without stone hints shows no stones", async () => {
  backend.state = { ...fresh(), stones: [] };
  await show();
  expect(screen.queryByText(/Gossip stones/)).toBeNull();
});

const elsewhere = (location: string, found: boolean): Elsewhere => ({
  item: `Item at ${location}`,
  player: "Zelda",
  location,
  found,
});

test("items elsewhere show once hinted, unfound first, found struck through", async () => {
  await show();
  expect(screen.queryByText(/Your items elsewhere/)).toBeNull();
  act(() =>
    backend.hints?.({
      payload: {
        seed: 7,
        hints: [],
        elsewhere: [elsewhere("Pot 1", true), elsewhere("Pot 3", false)],
      },
    }),
  );
  const head = screen.getByText("Your items elsewhere").closest("th");
  expect(within(head as HTMLElement).getByText("1/2")).toBeTruthy();
  const places = screen.getAllByText(/^Zelda's world: /);
  expect(places.map((p) => p.textContent)).toEqual([
    "Zelda's world: Pot 3",
    "Zelda's world: Pot 1",
  ]);
  const found = within(places[1]?.closest("tr") as HTMLElement).getByText(
    "Item at Pot 1",
  );
  expect(found.className).toContain("line-through");
});
