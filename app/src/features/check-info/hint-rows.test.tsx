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
  HintReadEvent,
  HintSource,
  RoomHintsEvent,
} from "@/bindings";
import { Checks } from "@/routes/checks/checks";
import { emptyState, hintSource, row, said } from "@/routes/checks/fixture";
import { init, load } from "@/stores/checks";
import { virtual } from "@/test/virtual";

/** A stone for tests, unread unless `says` tells what it reads, read by a
 * click unless `game`. */
const hint = (
  name: string,
  map: string,
  says: HintSource["says"] = null,
  game = false,
) => hintSource({ name, map, read: says !== null, game, says });

const hookshot = said({
  area: "Kokiri Forest",
  folder: "Kokiri Forest",
  item: "Hookshot",
  hash: "1",
});

const fresh = () =>
  emptyState({
    rows: [
      row("1", "Kokiri Forest", "Front left"),
      row("2", "Kokiri Forest", "Back left"),
    ],
    hints: [
      hint("FakeStone_02", "Lost Woods", [hookshot]),
      hint("FakeStone_01", "Fake Hill"),
    ],
  });

const backend = vi.hoisted(() => ({
  state: undefined as unknown as ChecksState,
  listener: undefined as ((e: { payload: ChecksEvent }) => void) | undefined,
  hints: undefined as ((e: { payload: RoomHintsEvent }) => void) | undefined,
  hintRead: undefined as ((e: { payload: HintReadEvent }) => void) | undefined,
}));
backend.state = fresh();

const checksReadHint = vi.hoisted(() =>
  vi.fn((_id: number, _name: string, read: boolean) =>
    Promise.resolve({
      status: "ok",
      data: read
        ? [
            {
              area: "Fake Hill",
              folder: "FakeHill",
              place: "",
              item: "Bow",
              hash: null,
              way: null,
            },
          ]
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
    hintReadEvent: {
      listen: (cb: (e: { payload: HintReadEvent }) => void) => {
        backend.hintRead = cb;
        return Promise.resolve(() => {});
      },
    },
  },
  commands: {
    checksState: () => Promise.resolve({ status: "ok", data: backend.state }),
    checksReadHint: (id: number, name: string, read: boolean) =>
      checksReadHint(id, name, read),
  },
}));

afterEach(() => {
  cleanup();
  backend.state = fresh();
  checksReadHint.mockClear();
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
    expect(checksReadHint).toHaveBeenCalledWith(7, "FakeStone_01", true),
  );
  expect(await screen.findByText("Fake Hill hides Bow")).toBeTruthy();
  expect(screen.getByText("2/2")).toBeTruthy();
  // Fake Hill's row comes first.
  const [first] = screen.getAllByRole("button", { name: "Mark unread" });
  fireEvent.click(first as HTMLElement);
  await waitFor(() =>
    expect(checksReadHint).toHaveBeenCalledWith(7, "FakeStone_01", false),
  );
  expect(await screen.findByRole("button", { name: "Read it" })).toBeTruthy();
});

test("a stone read in the game shows its hint at once, and can't be unread", async () => {
  backend.state = {
    ...fresh(),
    hints: [
      hint("FakeStone_02", "Lost Woods", [hookshot], true),
      hint("FakeStone_01", "Fake Hill"),
    ],
  };
  await show();
  fireEvent.click(screen.getByRole("button", { name: "Gossip stones" }));
  expect(screen.getByText("Read in the game")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Mark unread" })).toBeNull();
  act(() =>
    backend.hintRead?.({
      payload: {
        seed: 7,
        name: "FakeStone_01",
        says: [said({ area: "Fake Hill", item: "Bow" })],
      },
    }),
  );
  expect(screen.getByText("Fake Hill hides Bow")).toBeTruthy();
  expect(screen.getByText("2/2")).toBeTruthy();
  expect(screen.getAllByText("Read in the game")).toHaveLength(2);
  expect(screen.queryByRole("button", { name: "Read it" })).toBeNull();
  expect(checksReadHint).not.toHaveBeenCalled();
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
    hints: [hint("FakeStone_01", "Fake Hill", [lake])],
  };
  await show();
  expect(screen.getByText("Barren: Fake Lake")).toBeTruthy();
});

test("a seed without hints shows no hints", async () => {
  backend.state = { ...fresh(), hints: [] };
  await show();
  expect(screen.queryByText(/Gossip stones|Special hints/)).toBeNull();
});

/** The Fake Altar, telling of two checks once heard. */
const altar = (heard: boolean) =>
  hintSource({
    kind: "special",
    name: "FakeAltar",
    title: "Fake Altar",
    map: "Fake Temple",
    read: heard,
    game: heard,
    says: heard
      ? [hookshot, said({ place: "Back left", item: "Bow", hash: "2" })]
      : null,
  });

test("a special hint lists all it says, in a section of its own", async () => {
  backend.state = { ...fresh(), hints: [altar(true)] };
  await show();
  expect(screen.queryByText("Gossip stones")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Special hints" }));
  const told = screen.getByText("Fake Altar").closest("tr") as HTMLElement;
  expect(told.textContent).toContain("Fake Temple");
  expect(within(told).getByText("Kokiri Forest hides Hookshot")).toBeTruthy();
  expect(
    within(told).getByText("Back left in Fake Lake hides Bow"),
  ).toBeTruthy();
});

test("a check a heard hint names says what it holds, until Link has it", async () => {
  backend.state = { ...fresh(), hints: [altar(false)] };
  await show();
  expect(screen.queryByText(/^Holds /)).toBeNull();
  act(() =>
    backend.hintRead?.({
      payload: { seed: 7, name: "FakeAltar", says: altar(true).says ?? [] },
    }),
  );
  const held = screen.getByText("Holds the Bow");
  expect(held.closest("tr")?.textContent).toContain("Back left");
  // The Hookshot's hint names an area alone, so its check stays quiet.
  expect(screen.queryByText("Holds the Hookshot")).toBeNull();
  act(() =>
    backend.listener?.({
      payload: { seed: 7, hash: "2", checked: true, by: null, ticked: 9 },
    }),
  );
  expect(screen.queryByText("Holds the Bow")).toBeNull();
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
