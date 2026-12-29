import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Cell, ItemsState } from "@/bindings";
import { ItemsGrid } from "@/features/tracker/items-grid";
import { init, stop } from "@/stores/items";

const cell = (label: string, patch: Partial<Cell> = {}): Cell => ({
  section: "Inventory",
  label,
  icon: `Item_${label}`,
  glyph: "unknown",
  tier: 1,
  tiers: 1,
  count: null,
  row: null,
  hidden: false,
  ...patch,
});

/** The state as the backend sends it: all of it, fresh, every time. */
const state = (hammer: number): ItemsState =>
  ({
    run: null,
    cells: [
      cell("Bombs", { count: 20 }),
      cell("Hammer", { tier: hammer }),
      cell("Bow"),
      cell("Hookshot"),
      cell("Sun's Song", { section: "Songs" }),
      cell("Zelda's Lullaby", { section: "Songs" }),
    ],
    options: {
      size: "Medium",
      background: "#00ff00",
      sections: [
        { section: "Inventory", column: 1, width: 2, shown: true },
        { section: "Songs", column: 1, width: 2, shown: true },
      ],
    },
    goals: [],
    dogs: [],
    game_art: false,
  }) as ItemsState;

const backend = {
  listeners: [] as ((e: { payload: ItemsState }) => void)[],
  send(payload: ItemsState) {
    act(() => {
      for (const l of backend.listeners) l({ payload });
    });
  },
};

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
    itemsState: () => Promise.resolve({ status: "ok", data: state(0) }),
    itemsOptions: () => Promise.resolve({ status: "ok", data: null }),
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
  },
}));

/** How often a tile drew: its work per live state. */
const drawn = vi.hoisted(() => ({ tiles: 0 }));
vi.mock("@/features/tracker/tile", async (original) => {
  const real = await original<typeof import("@/features/tracker/tile")>();
  return {
    ...real,
    Tile: (props: Parameters<typeof real.Tile>[0]) => {
      drawn.tiles++;
      return real.Tile(props);
    },
  };
});

afterEach(() => {
  cleanup();
  stop();
  backend.listeners = [];
});

test("a live state redraws only the tile it changed", async () => {
  void init();
  render(<ItemsGrid />);
  await screen.findByRole("img", { name: "Hammer (missing)" });
  const before = drawn.tiles;
  backend.send(state(1));
  expect(screen.getByRole("img", { name: "Hammer" })).toBeTruthy();
  // The new tier, then its gain flash.
  expect(drawn.tiles - before).toBe(2);
  // The same state again changes nothing, so nothing draws.
  backend.send(state(1));
  expect(drawn.tiles - before).toBe(2);
});
