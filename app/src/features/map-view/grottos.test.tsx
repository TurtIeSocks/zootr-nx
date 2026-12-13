import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Pin, StonePin } from "@/bindings";
import { pin, state, stonePin } from "@/features/map-view/fixture";
import { placeOf } from "@/features/map-view/grottos";
import { MapPanel } from "@/features/map-view/map-panel";
import { row } from "@/routes/checks/fixture";
import { MapTab } from "@/routes/map-tab/map-tab";
import { useChecks } from "@/stores/checks";

const id = "FakeField_Child#h";
/** The grotto's mouth, away from where its checks stand. */
const MOUTH = [40, 0, 40] as const;

/** Fake Field: a check on the surface, and two and a stone in a grotto
 * whose mouth is away from where they stand. */
function field() {
  const inside = (hash: string) =>
    pin(hash, "FakeField_Child", 20, 20, null, id);
  return state({
    pins: [pin("1", "FakeField_Child", 10, 10), inside("5"), inside("6")],
    stones: [{ ...stonePin("FakeStone_01", 20, 20), grotto: id }],
    grottos: [{ id, map: "FakeField_Child", at: [...MOUTH] }],
  });
}

vi.mock("@/bindings", async () => {
  const { pin, stonePin, state } = await import("@/features/map-view/fixture");
  const id = "FakeField_Child#h";
  const inside = (hash: string) =>
    pin(hash, "FakeField_Child", 20, 20, null, id);
  const data = state({
    pins: [pin("1", "FakeField_Child", 10, 10), inside("5"), inside("6")],
    stones: [{ ...stonePin("FakeStone_01", 20, 20), grotto: id }],
    grottos: [{ id, map: "FakeField_Child", at: [40, 0, 40] }],
  });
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
});

const seed = () =>
  useChecks.setState({
    loaded: true,
    id: 7,
    picked: null,
    rows: [
      row("1", "Fake Field", "Field Chest"),
      row("5", "Fake Field", "Grotto Chest"),
      row("6", "Fake Field", "Grotto Scrub"),
    ],
    stones: [
      {
        name: "FakeStone_01",
        map: "Fake Field",
        read: false,
        game: false,
        hint: null,
      },
    ],
  });

/** Where the mark `key` draws: its disc's middle, or its stone's foot,
 * from its outline (`M x-s z-1.4s H x+s V z+0.4s ...`). */
function spotOf(key: string): [number, number] {
  const mark = document.querySelector(`[data-pin="${key}"]`);
  const disc = mark?.querySelector("circle:not([data-hint])");
  if (disc)
    return [Number(disc.getAttribute("cx")), Number(disc.getAttribute("cy"))];
  const d = mark?.querySelector("path")?.getAttribute("d") ?? "";
  const [left = 0, , right = 0, low = 0] = (
    d.match(/-?[\d.]+(e-?\d+)?/g) ?? []
  ).map(Number);
  const x = (left + right) / 2;
  return [x, low - 0.4 * (right - x)];
}

test("a check or stone in a grotto stands at its mouth, any other where it is", () => {
  const place = placeOf(field());
  const [surface, inside] = field().pins as [Pin, Pin];
  const [stone] = field().stones as [StonePin];
  expect(place(surface)).toEqual([10, 10]);
  expect(place(inside)).toEqual([MOUTH[0], MOUTH[2]]);
  expect(place(stone)).toEqual([MOUTH[0], MOUTH[2]]);
});

/** Opens Fake Field from the world map. */
async function openField() {
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: "Fake Field" }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

/** The grotto's checks and stone ring its mouth, none on another, and the
 * surface check stays where it is. */
function expectFanned() {
  const marks = ["5", "6", "stone:FakeStone_01"].map(spotOf);
  for (const [x, z] of marks) {
    const off = Math.hypot(x - MOUTH[0], z - MOUTH[2]);
    expect(off).toBeGreaterThan(0);
    expect(off).toBeLessThan(15);
  }
  const apart = marks.flatMap((a, i) =>
    marks.slice(i + 1).map((b) => Math.hypot(a[0] - b[0], a[1] - b[1])),
  );
  const r = Number(
    document.querySelector('[data-pin="5"] circle')?.getAttribute("r"),
  );
  for (const d of apart) expect(d).toBeGreaterThan(2 * r - 1e-6);
  expect(spotOf("1")).toEqual([10, 10]);
}

test("the map fans a grotto's pins round its mouth, and a pin opens its card", async () => {
  seed();
  render(<MapTab />);
  await openField();
  expectFanned();
  fireEvent.click(screen.getByRole("button", { name: /^Grotto Chest,/ }));
  const card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(card.textContent).toContain("Grotto Chest");
});

test("the minimap fans a grotto's pins round its mouth too", async () => {
  seed();
  render(
    <MapPanel state={field()} filter="map.filter" follow="following" bare />,
  );
  await openField();
  expectFanned();
});
