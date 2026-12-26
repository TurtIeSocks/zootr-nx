import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Row } from "@/bindings";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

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

/** One pin, for check 1 with check 2 as its twin. */
const pins = [{ ...pin("1", "FakeField_Child", 10, 20), also: ["2"] }];

/** The two checks, the lead (1) done or not: while it isn't, the pin is
 * marked for it, and once it is, the twin takes the same node over. */
const rows = (done: boolean): Row[] =>
  ["1", "2"].map((h) =>
    row(h, "Fake Field", `c${h}`, {
      status: "in_logic",
      checked: h === "1" && done,
      spot: { ...row(h, "Fake Field", "x").spot, kind: "chest" },
    } as Partial<Row>),
  );

const wait = (ms: number) =>
  act(() => new Promise<void>((r) => setTimeout(r, ms)));

/** The map with the twin pair, `picked` picked, the lead not done. */
async function mounted(picked: string) {
  useUi.setPath("map.follow", {
    mode: "following",
    level: { area: "FakeField", age: 0, floor: null },
  });
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: rows(false),
    stones: [],
    picked,
  });
  const view = render(
    <MapPanel
      state={state({ areas: [field()], pins })}
      filter="map.filter"
      follow="following"
      popOut
    />,
  );
  await wait(500);
  return view;
}

const card = () => screen.queryByRole("dialog", { name: "Check detail" });

test("the twin picked has its card once the lead's done and the twin takes its pin over", async () => {
  await mounted("2");
  expect(card()).toBeNull();
  await act(async () => useChecks.setState({ rows: rows(true) }));
  await wait(200);
  expect(card()).not.toBeNull();
});

test("the lead picked loses its card once the lead's done and the twin takes its pin over", async () => {
  await mounted("1");
  expect(card()).not.toBeNull();
  await act(async () => useChecks.setState({ rows: rows(true) }));
  await wait(200);
  expect(card()).toBeNull();
});
