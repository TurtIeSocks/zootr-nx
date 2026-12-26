import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Row } from "@/bindings";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** How often the cards' host drew: the mock calls the real component inside
 * its own, so a draw of the host is a draw of this one. */
const host = vi.hoisted(() => ({ draws: 0 }));
vi.mock("@/features/map-view/panel-cards", async (original) => {
  const real =
    await original<typeof import("@/features/map-view/panel-cards")>();
  return {
    ...real,
    PanelCards: (props: Parameters<typeof real.PanelCards>[0]) => {
      host.draws++;
      return real.PanelCards(props);
    },
  };
});
vi.mock("@/bindings", () => ({
  commands: {
    mapPopOut: async () => ({ status: "ok", data: null }),
    mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
    mapHere: async () => ({ status: "ok", data: null }),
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

const pins = ["1", "2", "3"].map((h, i) =>
  pin(h, "FakeField_Child", 10 + i * 20, 20),
);
const rows = (): Row[] =>
  pins.map((p) =>
    row(p.hash, "Fake Field", `c${p.hash}`, {
      status: "in_logic",
      spot: { ...row(p.hash, "Fake Field", "x").spot, kind: "chest" },
    } as Partial<Row>),
  );

const wait = (ms: number) =>
  act(() => new Promise<void>((r) => setTimeout(r, ms)));

/** The map panel, on the Fake Field and showing every pin. */
async function mounted() {
  useUi.setPath("map.follow", {
    mode: "following",
    level: { area: "FakeField", age: 0, floor: null },
  });
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: rows(),
    stones: [],
    picked: null,
  });
  const view = render(
    <MapPanel
      state={state({ areas: [field()], pins })}
      filter="map.filter"
      follow="following"
      popOut
    />,
  );
  await wait(700);
  return view;
}

/** Runs `change`, lets the map settle, and says how often the host drew. */
async function counted(change: () => unknown) {
  const before = host.draws;
  await act(async () => {
    await change();
  });
  await wait(400);
  return host.draws - before;
}

/** The pin of `hash` in `container`. */
function pinOf(container: HTMLElement, hash: string) {
  const found = container.querySelector(`g[data-pin="${hash}"]`);
  if (!found) throw new Error(`no pin ${hash}`);
  return found;
}

test("hovering a pin draws the cards' host no more, though its card comes", async () => {
  const { container, findByRole } = await mounted();
  // The counter sees a draw at all.
  expect(host.draws).toBeGreaterThan(0);
  const hovered = await counted(() =>
    fireEvent.pointerEnter(pinOf(container, "1")),
  );
  expect(await findByRole("dialog", { name: "Check preview" })).toBeTruthy();
  expect(hovered).toBe(0);
});

test("picking a pin draws the cards' host no more, though its card comes", async () => {
  const { container, findByRole } = await mounted();
  expect(host.draws).toBeGreaterThan(0);
  const picked = await counted(() => fireEvent.click(pinOf(container, "2")));
  expect(await findByRole("dialog", { name: "Check detail" })).toBeTruthy();
  expect(picked).toBe(0);
});
