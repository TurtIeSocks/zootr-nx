import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Stone } from "@/bindings";
import { row } from "@/routes/checks/fixture";
import { MapTab } from "@/routes/map-tab/map-tab";
import { useChecks } from "@/stores/checks";

const checksReadStone = vi.hoisted(() =>
  vi.fn((_id: number, _name: string, read: boolean) =>
    Promise.resolve({
      status: "ok",
      data: read
        ? {
            area: "Kokiri Forest",
            folder: "KokiriForest",
            place: "",
            item: "Hookshot",
            hash: "1",
            way: null,
          }
        : null,
    }),
  ),
);

vi.mock("@/bindings", async () => {
  const { stonePin, state } = await import("@/features/map-view/fixture");
  return {
    commands: {
      mapState: () =>
        Promise.resolve({
          status: "ok",
          data: state({ stones: [stonePin("FakeStone_01", 30, 30)] }),
        }),
      mapPopOut: () => Promise.resolve({ status: "ok", data: null }),
      mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
      mapHere: () => Promise.resolve({ status: "error", error: "no game" }),
      gameClock: () => Promise.resolve({ status: "error", error: "no game" }),
      mapUnseen: () =>
        Promise.resolve({
          status: "ok",
          data: { unmapped: [], unvisited: [] },
        }),
      checksDetails: () =>
        Promise.resolve({
          status: "ok",
          data: { steps: [], ages: [], room: null },
        }),
      checksReadStone: (id: number, name: string, read: boolean) =>
        checksReadStone(id, name, read),
    },
    events: {},
  };
});

afterEach(() => {
  cleanup();
  checksReadStone.mockClear();
  useChecks.setPath("picked", null);
});

const unread: Stone = {
  name: "FakeStone_01",
  map: "Fake Field",
  read: false,
  game: false,
  hint: null,
};

/** The tab on Fake Field, with one check and one stone. */
async function open(stones: Stone[] = [unread]) {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [row("1", "Fake Field", "Near", { status: "in_logic" })],
    stones,
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

test("an unread stone is a grey ? until read, then its hint in purple", async () => {
  await open();
  const pin = screen.getByRole("button", { name: "Gossip stone, unread" });
  expect(pin.querySelector("path")?.getAttribute("fill")).toBe(
    "var(--color-ink-faint)",
  );
  expect(pin.textContent).toBe("?");
  fireEvent.click(pin);
  const card = await screen.findByRole("dialog", { name: "Gossip stone" });
  expect(card.textContent).toContain("Gossip stone");
  fireEvent.click(screen.getByRole("button", { name: "Read it" }));
  await waitFor(() =>
    expect(checksReadStone).toHaveBeenCalledWith(7, "FakeStone_01", true),
  );
  const read = await screen.findByRole("button", {
    name: "Gossip stone: Kokiri Forest hides Hookshot",
  });
  expect(read.querySelector("path")?.getAttribute("fill")).toBe(
    "var(--color-ap-ink)",
  );
  expect(read.textContent).toBe("");
  expect(await screen.findByText("Kokiri Forest hides Hookshot")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Mark unread" }));
  await waitFor(() =>
    expect(checksReadStone).toHaveBeenCalledWith(7, "FakeStone_01", false),
  );
  expect(
    await screen.findByRole("button", { name: "Gossip stone, unread" }),
  ).toBeTruthy();
});

test("a stone read in the game is purple, its card saying so with no Mark unread", async () => {
  await open([
    {
      ...unread,
      read: true,
      game: true,
      hint: {
        area: "Kokiri Forest",
        folder: "KokiriForest",
        place: "",
        item: "Hookshot",
        hash: "1",
        way: null,
      },
    },
  ]);
  const pin = screen.getByRole("button", {
    name: "Gossip stone: Kokiri Forest hides Hookshot",
  });
  expect(pin.querySelector("path")?.getAttribute("fill")).toBe(
    "var(--color-ap-ink)",
  );
  fireEvent.click(pin);
  const card = await screen.findByRole("dialog", { name: "Gossip stone" });
  expect(card.textContent).toContain("Kokiri Forest hides Hookshot");
  expect(card.textContent).toContain("Read in the game");
  expect(screen.queryByRole("button", { name: "Mark unread" })).toBeNull();
});

test("a seed without stone hints pins no stones", async () => {
  await open([]);
  expect(screen.getByRole("button", { name: "Near, Available" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Gossip stone/ })).toBeNull();
});

test("an unread stone counts on its area's badge as a hint, a read one doesn't", async () => {
  await open();
  fireEvent.click(
    screen.getByRole("button", { name: "Back to the world map" }),
  );
  const badge = await screen.findByRole("button", { name: /^Fake Field:/ });
  expect(badge.textContent).toBe("2");
  expect(badge.getAttribute("aria-label")).toBe("Fake Field: 1 check, 1 hint");
  expect(badge.querySelector("[data-hints]")).toBeTruthy();
  act(() => useChecks.setPath("stones", [{ ...unread, read: true }]));
  expect(badge.textContent).toBe("1");
  expect(badge.querySelector("[data-hints]")).toBeNull();
});
