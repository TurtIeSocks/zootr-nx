import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Cell, ItemsState } from "@/bindings";
import { TrackerWindow } from "@/routes/pop-out/tracker-window/tracker-window";
import { stop } from "@/stores/items";
import { POP, useUi } from "@/stores/ui";

const cell = (label: string): Cell => ({
  section: "Inventory",
  label,
  icon: `Item_${label}`,
  glyph: "unknown",
  tier: 1,
  tiers: 1,
  count: null,
  row: null,
  hidden: false,
});

const state = {
  run: null,
  cells: [cell("Bombs")],
  options: {
    size: "Medium",
    background: "#00ff00",
    sections: [{ section: "Inventory", column: 1, width: 2, shown: true }],
  },
  goals: [],
  dogs: [],
  game_art: false,
} as ItemsState;

/** How many times the window drew its grid's box. */
const frame = vi.hoisted(() => ({ draws: 0 }));

vi.mock("@/features/tracker", async (actual) => {
  const real = await actual<typeof import("@/features/tracker")>();
  return {
    ...real,
    ItemsGrid: (props: Parameters<typeof real.ItemsGrid>[0]) => {
      frame.draws += 1;
      return <real.ItemsGrid {...props} />;
    },
  };
});

vi.mock("@/bindings", () => ({
  FLOAT_BAR: 28,
  TRACKER_COLUMNS: 10,
  TRACKER_MAX_GAP: 24,
  events: { itemsEvent: { listen: () => Promise.resolve(() => {}) } },
  commands: {
    itemsState: () => Promise.resolve({ status: "ok", data: state }),
    itemsOptions: () => Promise.resolve({ status: "ok", data: null }),
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
  },
}));

/** The re-check the window subscribed. */
let recheck: (() => void) | undefined;

/** jsdom reports a viewport no window has. This one is the grid's own. */
Object.defineProperty(window, "innerWidth", { value: 300, configurable: true });
Object.defineProperty(window, "innerHeight", {
  value: 100,
  configurable: true,
});

/** The window the piece gets, with every call recorded. Its frame is the
 * page's own size, so its bar measures nothing. */
const win = {
  label: "tracker",
  setTitle: vi.fn(() => Promise.resolve()),
  setSize: vi.fn(() => Promise.resolve()),
  outerSize: vi.fn(() => Promise.resolve({ width: 300, height: 100 })),
  scaleFactor: vi.fn(() => Promise.resolve(1)),
  onResized: vi.fn(() => Promise.resolve(() => {})),
};

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => win,
  PhysicalSize: class {
    constructor(
      public width: number,
      public height: number,
    ) {}
  },
}));

/** jsdom measures nothing, so every box is `box`. */
let box = { width: 300, height: 100 };
HTMLElement.prototype.getBoundingClientRect = () =>
  ({
    ...box,
    top: 0,
    left: 0,
    right: box.width,
    bottom: box.height,
    x: 0,
    y: 0,
    toJSON: () => "",
  }) as DOMRect;

globalThis.ResizeObserver = class {
  constructor(cb: () => void) {
    recheck = cb;
  }
  observe() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

afterEach(() => {
  cleanup();
  stop();
  recheck = undefined;
  box = { width: 300, height: 100 };
  useUi.setState({ pop: { ...POP, mode: "window", collapsed: false } });
  vi.clearAllMocks();
});

test("the window is asked for its tiles once, and not again for the same tiles", async () => {
  render(<TrackerWindow />);
  expect(await screen.findByRole("img", { name: "Bombs" })).toBeTruthy();

  await act(async () => recheck?.());
  expect(win.setSize).toHaveBeenCalledTimes(1);
  expect(win.setSize).toHaveBeenCalledWith({ width: 300, height: 100 });

  // Re-measured with nothing changed: the same size is the size already
  // asked for, and asking again is a resize event per beat for nothing.
  await act(async () => recheck?.());
  expect(win.setSize).toHaveBeenCalledTimes(1);

  // The grid got taller, so it's a size that was never asked for.
  box = { width: 300, height: 140 };
  await act(async () => recheck?.());
  expect(win.setSize).toHaveBeenCalledTimes(2);
  expect(win.setSize).toHaveBeenLastCalledWith({ width: 300, height: 140 });
});

test("a change of the pop out's collapsed state doesn't draw the window's frame", async () => {
  render(<TrackerWindow />);
  await screen.findByRole("img", { name: "Bombs" });
  const before = frame.draws;
  act(() => {
    useUi.setState({ pop: { ...POP, mode: "window", collapsed: true } });
  });
  expect(frame.draws).toBe(before);
});
