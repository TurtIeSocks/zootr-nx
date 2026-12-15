import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { row } from "@/routes/checks/fixture";
import { MapTab } from "@/routes/map-tab/map-tab";
import { useChecks } from "@/stores/checks";

vi.mock("@/bindings", async () => {
  const { roomed } = await import("@/features/map-view/fixture");
  const data = roomed();
  return {
    commands: {
      mapState: () => Promise.resolve({ status: "ok", data }),
      mapPopOut: () => Promise.resolve({ status: "ok", data: null }),
      mapHere: () => Promise.resolve({ status: "error", error: "no game" }),
      gameClock: () => Promise.resolve({ status: "error", error: "no game" }),
      mapUnseen: () =>
        Promise.resolve({
          status: "ok",
          data: { unmapped: [], unvisited: [] },
        }),
      checksDetails: () =>
        Promise.resolve({ status: "ok", data: { steps: [], ages: [] } }),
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
  fireEvent.click(screen.getByRole("button", { name: "Fake Field" }));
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

test("a room's badge wears a padlock while its map is out of reach", async () => {
  seed();
  render(<MapTab />);
  await openField();
  act(() => useChecks.setPath("unreached", [["FakeField_Child"], []]));
  expect(badge().getAttribute("aria-label")).toBe(
    "Fake Field grotto, out of reach",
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
