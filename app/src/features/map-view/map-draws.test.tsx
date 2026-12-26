import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Row } from "@/bindings";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** How often a pin's icon and the map's frame drew: every pin draws a
 * kind icon, and the frame draws the area search. */
const draws = vi.hoisted(() => ({ pins: 0, frame: 0 }));
const here = vi.hoisted(() => ({
  at: [50, 0, 36] as [number, number, number],
}));

vi.mock("@/features/map-view/kind-icon", () => ({
  KindIcon: () => {
    draws.pins++;
    return null;
  },
}));
vi.mock("@/features/map-view/area-search", () => ({
  AreaSearch: () => {
    draws.frame++;
    return null;
  },
}));
vi.mock("@/bindings", () => ({
  commands: {
    mapPopOut: async () => ({ status: "ok", data: null }),
    mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
    mapHere: async () => ({
      status: "ok",
      data: {
        map: "FakeField_Child",
        at: here.at,
        floor: null,
        yaw: 0,
        child: true,
      },
    }),
    gameClock: async () => ({ status: "error", error: "no game" }),
    mapUnseen: async () => ({
      status: "ok",
      data: { unmapped: [], unvisited: [] },
    }),
    checksDetails: async () => ({
      status: "ok",
      data: { steps: [], ages: [], room: null },
    }),
  },
  events: {},
}));

import { MapPanel } from "@/features/map-view";
import { field, pin, state } from "@/features/map-view/fixture";

afterEach(cleanup);

const N = 40;
const pins = Array.from({ length: N }, (_, i) =>
  pin(
    String(i),
    "FakeField_Child",
    2 + (i % 10) * 9,
    2 + Math.floor(i / 10) * 9,
  ),
);
const seeded = state({ areas: [field()], pins });
const rowsOf = (): Row[] =>
  pins.map((p) =>
    row(p.hash, "Fake Field", `c${p.hash}`, {
      status: "in_logic",
      spot: { ...row(p.hash, "Fake Field", "x").spot, kind: "chest" },
    } as Partial<Row>),
  );

const wait = (ms: number) =>
  act(() => new Promise<void>((r) => setTimeout(r, ms)));

/** Runs `change`, lets the map settle, and says how often pins and the
 * frame drew meanwhile. */
async function counted(change: () => unknown, ms = 100) {
  const before = { ...draws };
  await act(async () => {
    await change();
  });
  await wait(ms);
  return { pins: draws.pins - before.pins, frame: draws.frame - before.frame };
}

/** The element `selector` finds in `container`. */
function find(container: HTMLElement, selector: string) {
  const found = container.querySelector(selector);
  if (!found) throw new Error(`nothing matches ${selector}`);
  return found;
}

async function mounted() {
  useUi.setPath("map.follow", {
    mode: "following",
    level: { area: "FakeField", age: 0, floor: null },
  });
  const rows = rowsOf();
  useChecks.setState({ loaded: true, id: 7, rows, stones: [] });
  const view = render(
    <MapPanel state={seeded} filter="map.filter" follow="following" popOut />,
  );
  await wait(700);
  return { ...view, rows };
}

test("Link moving, a zoom button and the pin size draw no frame, and hovering draws no pin", async () => {
  const { container } = await mounted();
  // The counters see a draw at all.
  expect(draws.pins).toBeGreaterThanOrEqual(N);
  expect(draws.frame).toBeGreaterThan(0);
  const moved = await counted(() => {
    here.at = [90, 0, 60];
  }, 600);
  expect(moved.frame).toBe(0);
  const zoomed = await counted(() =>
    fireEvent.click(find(container, '[aria-label="Zoom in"]')),
  );
  expect(zoomed.frame).toBe(0);
  const sized = await counted(() => useUi.setPath("mapPinSize", 1.5));
  expect(sized.frame).toBe(0);
  const hovered = await counted(
    () => fireEvent.pointerEnter(find(container, 'g[data-pin="7"]')),
    400,
  );
  expect(hovered.pins).toBe(0);
});

test("collecting one check draws the pin that changed, not every pin", async () => {
  const { rows } = await mounted();
  expect(draws.pins).toBeGreaterThanOrEqual(N);
  const collected = await counted(() => {
    const next = rows.slice();
    next[5] = { ...rows[5], status: "done", checked: true } as Row;
    useChecks.setState({ rows: next });
  });
  expect(collected.pins).toBeGreaterThan(0);
  expect(collected.pins).toBeLessThan(5);
});

test("a check's status moving draws the pin that changed, and none of the map's controls", async () => {
  const { rows } = await mounted();
  expect(draws.frame).toBeGreaterThan(0);
  const moved = await counted(() => {
    const next = rows.slice();
    next[5] = { ...rows[5], status: { needs: { items: ["Hookshot"] } } } as Row;
    useChecks.setState({ rows: next });
  });
  expect(moved.pins).toBeGreaterThan(0);
  expect(moved.pins).toBeLessThan(5);
  expect(moved.frame).toBe(0);
});
