import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Frame } from "@/bindings";
import { PopOut } from "@/features/window-frame/pop-out";
import { useGameFrame } from "@/stores/game-frame";
import { POP, useUi } from "@/stores/ui";

/** Tells the pop out where the game's window is, as the app's event does. */
let onGame: ((e: { payload: Frame | null }) => void) | undefined;

const GAME: Frame = { x: 100, y: 100, width: 1280, height: 720 };

const quiet = vi.hoisted(() => ({
  listen: () => Promise.resolve(() => {}),
}));

vi.mock("@/bindings", () => ({
  FLOAT_BAR: 28,
  commands: {
    popOutShape: () =>
      Promise.resolve({
        status: "ok",
        data: { reopen: false, game: null, on: null, staged: false },
      }),
    overlayArranging: () => Promise.resolve(false),
  },
  events: {
    arranging: quiet,
    hovered: quiet,
    gameFrame: {
      listen: (cb: (e: { payload: Frame | null }) => void) => {
        onGame = cb;
        return Promise.resolve(() => {});
      },
    },
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: "map",
    show: () => Promise.resolve(),
    onMoved: () => Promise.resolve(() => {}),
    onResized: () => Promise.resolve(() => {}),
  }),
  PhysicalPosition: class {},
}));

/** How often the bar drew: it draws with the pop out's own component. */
const drawn = vi.hoisted(() => ({ bars: 0 }));
vi.mock("@/features/window-frame/float-bar", async (original) => {
  const real =
    await original<typeof import("@/features/window-frame/float-bar")>();
  return {
    ...real,
    FloatBar: (props: Parameters<typeof real.FloatBar>[0]) => {
      drawn.bars++;
      return real.FloatBar(props);
    },
  };
});

beforeEach(() => {
  useGameFrame.setState({ frame: null });
  useUi.setState({ pop: { ...POP, mode: "docked", collapsed: false } });
});

afterEach(() => {
  cleanup();
  onGame = undefined;
});

const show = () =>
  render(
    <PopOut title="Map">
      <p>The map</p>
    </PopOut>,
  );

test("a new game frame doesn't draw the pop out's frame or bar", async () => {
  show();
  await act(async () => {});
  const before = drawn.bars;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  act(() => onGame?.({ payload: GAME }));
  act(() => onGame?.({ payload: { ...GAME, x: 140 } }));
  expect(drawn.bars).toBe(before);
  expect(useGameFrame.getState().frame).toEqual({ ...GAME, x: 140 });
});

test("the bar waits for the game while docked with none, and stops when a frame comes", async () => {
  show();
  await act(async () => {});
  expect(screen.getByText(/Waiting for the game/)).toBeTruthy();
  act(() => onGame?.({ payload: GAME }));
  expect(screen.queryByText(/Waiting for the game/)).toBeNull();
  act(() => onGame?.({ payload: null }));
  expect(screen.getByText(/Waiting for the game/)).toBeTruthy();
});

test("a pop out that closes leaves no game frame behind", async () => {
  show();
  await act(async () => {});
  act(() => onGame?.({ payload: GAME }));
  cleanup();
  expect(useGameFrame.getState().frame).toBeNull();
});
