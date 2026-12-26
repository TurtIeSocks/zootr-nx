import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Stone } from "@/bindings";
import { row } from "@/routes/checks/fixture";
import { MapTab } from "@/routes/map-tab/map-tab";
import { useChecks } from "@/stores/checks";

vi.mock("@/bindings", async () => {
  const { room, roomed, stonePin } = await import(
    "@/features/map-view/fixture"
  );
  const data = roomed();
  // A stone on the field, and one in the grotto.
  data.stones = [
    stonePin("FakeStone_01", 12, 12),
    { ...stonePin("FakeStone_02", 150, 92), floor: "1F", room: room().name },
    // And one in the keep, behind its door on the field.
    { ...stonePin("FakeStone_03", 10, 10), map: "FakeKeep", floor: "B1" },
  ];
  data.doors = [
    {
      id: "fake-keep",
      label: "Fake Keep",
      dungeon: "FakeKeep",
      map: "FakeField_Child",
      at: [60, 0, 60],
    },
  ];
  return {
    commands: {
      mapState: () => Promise.resolve({ status: "ok", data }),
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
      minimapDrawer: () => Promise.resolve({ status: "ok", data: null }),
    },
    events: { drawerCard: { listen: () => Promise.resolve(() => {}) } },
  };
});

afterEach(() => {
  cleanup();
  useChecks.setPath("picked", null);
  useChecks.setPath("unreached", [[], []]);
});

/** The field's check and the grotto's two, `done` of them ticked. */
const seed = (...done: string[]) =>
  useChecks.setState({
    loaded: true,
    id: 7,
    picked: null,
    rows: [
      row("1", "Fake Field", "Field Chest"),
      row("5", "Fake Field", "Grotto Chest"),
      row("6", "Fake Field", "Grotto Scrub"),
    ].map((r) => ({ ...r, checked: done.includes(r.spot.hash) })),
    stones: [],
  });

/** Opens Fake Field from the world map. */
async function openField() {
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

/** The room badge, by its label. */
const badge = () => screen.getByRole("button", { name: /^Fake Field grotto/ });

test("a room's badge counts its checks left, and its checks aren't on its host", async () => {
  seed("6");
  render(<MapTab />);
  await openField();
  expect(badge().textContent).toBe("1");
  expect(screen.queryByRole("button", { name: /^Grotto Chest,/ })).toBeNull();
  expect(screen.getByRole("button", { name: /^Field Chest,/ })).toBeTruthy();
});

test("a room's badge leaves out an excluded check, as an area's badge does", async () => {
  seed();
  const rows = useChecks.getState().rows;
  useChecks.setPath(
    "rows",
    rows.map((r) =>
      r.spot.hash === "5" ? { ...r, spot: { ...r.spot, excluded: true } } : r,
    ),
  );
  render(<MapTab />);
  await openField();
  expect(badge().textContent).toBe("1");
});

/** A seed's stone, `read` or not. */
const stone = (name: string, read: boolean): Stone => ({
  name,
  map: "Fake Field",
  read,
  game: false,
  hint: null,
});

test("every badge counts the hints there not yet read, and names both", async () => {
  seed("6");
  useChecks.setPath("stones", [
    stone("FakeStone_01", false),
    stone("FakeStone_02", false),
  ]);
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  // The field's check and the grotto's one left, and both stones.
  const field = screen.getByRole("button", { name: /^Fake Field:/ });
  expect(field.textContent).toBe("4");
  expect(field.getAttribute("aria-label")).toBe(
    "Fake Field: 2 checks, 2 hints",
  );
  expect(field.querySelector("[data-hints]")).toBeTruthy();
  fireEvent.click(field);
  await screen.findByRole("img", { name: "Map of Fake Field" });
  expect(badge().textContent).toBe("2");
  expect(badge().getAttribute("aria-label")).toBe(
    "Fake Field grotto: 1 check, 1 hint",
  );
  act(() =>
    useChecks.setPath("stones", [
      stone("FakeStone_01", false),
      stone("FakeStone_02", true),
    ]),
  );
  expect(badge().textContent).toBe("1");
  expect(badge().getAttribute("aria-label")).toBe(
    "Fake Field grotto: 1 check, 0 hints",
  );
  expect(badge().querySelector("[data-hints]")).toBeNull();
});

test("a door's badge counts the hints behind it not yet read", async () => {
  seed();
  useChecks.setPath("stones", [stone("FakeStone_03", false)]);
  render(<MapTab />);
  await openField();
  const door = screen.getByRole("button", { name: /^Fake Keep:/ });
  expect(door.textContent).toBe("1");
  expect(door.getAttribute("aria-label")).toBe("Fake Keep: 0 checks, 1 hint");
  act(() => useChecks.setPath("stones", [stone("FakeStone_03", true)]));
  expect(door.textContent).toBe("0");
});

test("a room's badge wears a padlock while its map is out of reach", async () => {
  seed();
  render(<MapTab />);
  await openField();
  act(() => useChecks.setPath("unreached", [["FakeField_Child"], []]));
  expect(badge().getAttribute("aria-label")).toBe(
    "Fake Field grotto: 2 checks, 0 hints, out of reach",
  );
});

test("a room's badge opens its plan, where its checks stand", async () => {
  seed();
  render(<MapTab />);
  await openField();
  fireEvent.click(badge());
  await screen.findByRole("img", { name: "Map of Fake Field grotto" });
  expect(screen.getByRole("button", { name: /^Grotto Chest,/ })).toBeTruthy();
  expect(screen.getByRole("button", { name: /^Grotto Scrub,/ })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Field Chest,/ })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /^Grotto Chest,/ }));
  const card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(card.textContent).toContain("Grotto Chest");
});
