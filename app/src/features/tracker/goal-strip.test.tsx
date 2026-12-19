import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { GoalLine, GoalMark, ItemsState } from "@/bindings";
import { ItemsGrid } from "@/features/tracker/items-grid";
import { toasts } from "@/lib/toast";
import { init, stop } from "@/stores/items";

const mark = (reads: string, patch: Partial<GoalMark> = {}): GoalMark => ({
  label: reads,
  reads,
  now: "false",
  want: "true",
  met: false,
  error: null,
  ...patch,
});

/** The bridge's line: `4 of medallions` with `have` held, and Bongo Bongo
 * beaten or not. */
const bridge = (have: number, bongo: boolean): GoalLine => ({
  gate: "Bridge",
  progress: {
    met: have >= 4 && bongo,
    parts: [
      mark("Any 4 of the 6 medallions", {
        label: "4 of medallions",
        now: String(have),
        want: "4",
        met: have >= 4,
      }),
      mark("Bongo Bongo beaten", { now: String(bongo), met: bongo }),
    ],
    ways: [],
  },
});

const state = (goals: GoalLine[]): ItemsState => ({
  run: "run-1",
  cells: [],
  goals,
  options: { sections: [] },
  game_art: false,
});

const backend = {
  listeners: [] as ((e: { payload: ItemsState }) => void)[],
  send(payload: ItemsState) {
    act(() => {
      for (const l of backend.listeners) l({ payload });
    });
  },
};

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ label: "main" }),
}));

vi.mock("@/bindings", () => ({
  TRACKER_COLUMNS: 10,
  TRACKER_MAX_GAP: 24,
  events: {
    itemsEvent: {
      listen: (cb: (e: { payload: ItemsState }) => void) => {
        backend.listeners.push(cb);
        return Promise.resolve(() => {});
      },
    },
  },
  commands: {
    itemsState: () =>
      Promise.resolve({ status: "ok", data: state([bridge(2, false)]) }),
    itemsOptions: () => Promise.resolve({ status: "ok", data: null }),
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
  },
}));

afterEach(() => {
  cleanup();
  stop();
  backend.listeners = [];
});

const awaits = () => toasts().filter((t) => t.text === "The bridge awaits");

test("the strip marks each part, counts an N of as pips, and turns gold once met", async () => {
  void init();
  render(<ItemsGrid />);

  const medallions = await screen.findByLabelText(
    "Any 4 of the 6 medallions: not yet",
  );
  expect(medallions.querySelectorAll(".bg-current")).toHaveLength(2);
  expect(medallions.textContent).toContain("2/4");
  expect(screen.getByLabelText("Bongo Bongo beaten: not yet")).toBeTruthy();
  expect(screen.getByText("needs both")).toBeTruthy();

  backend.send(state([bridge(4, true)]));
  expect(screen.getByLabelText("Any 4 of the 6 medallions: done")).toBeTruthy();
  expect(screen.queryByText("needs both")).toBeNull();
  expect(
    screen.getByText("The bridge awaits").closest(".bg-gold-soft"),
  ).toBeTruthy();
  expect(awaits()).toHaveLength(1);

  // A later state that still meets it toasts nothing more.
  backend.send(state([bridge(5, true)]));
  expect(awaits()).toHaveLength(1);
});

test("a seed whose gates wait on no goal draws no strip", async () => {
  void init();
  render(<ItemsGrid />);
  await screen.findByText(/Rainbow Bridge/);

  backend.send(state([]));
  expect(screen.queryByText(/Rainbow Bridge/)).toBeNull();
});
