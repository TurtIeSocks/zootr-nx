import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Cell, ItemsState, Section } from "@/bindings";
import { SectionWindow } from "@/items/section-window";
import { stop, useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

const cell = (label: string, section: Section): Cell => ({
  section,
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
  cells: [cell("Bombs", "Inventory"), cell("Sun's Song", "Songs")],
  options: {
    size: "Medium",
    background: "#00ff00",
    sections: [
      { section: "Inventory", column: 1, width: 2, shown: true },
      // Hidden in the grid, and still a window of its own.
      { section: "Songs", column: 2, width: 1, shown: false },
    ],
  },
  game_art: false,
} as ItemsState;

vi.mock("@/bindings", () => ({
  TRACKER_COLUMNS: 10,
  TRACKER_MAX_GAP: 24,
  events: { itemsEvent: { listen: () => Promise.resolve(() => {}) } },
  commands: {
    itemsState: () => Promise.resolve({ status: "ok", data: state }),
    itemsOptions: () => Promise.resolve({ status: "ok", data: null }),
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
  },
}));

/** What the window was asked to do, in the order it was asked. */
let calls: string[] = [];
/** The handlers and the re-check the piece subscribed. */
let onMove: ((e: { payload: { x: number; y: number } }) => void) | undefined;
let onResize: (() => void) | undefined;
let recheck: (() => void) | undefined;

/** jsdom reports a viewport no window has. This one is the box's own. */
Object.defineProperty(window, "innerWidth", { value: 300, configurable: true });
Object.defineProperty(window, "innerHeight", {
  value: 100,
  configurable: true,
});

/** The window a piece gets, with every call recorded. Its frame is 332x128
 * over a 300x100 page, so its own bar takes 32x28. */
const win = {
  setTitle: vi.fn(() => void calls.push("title")),
  setSize: vi.fn(() => void calls.push("size")),
  show: vi.fn(() => {
    calls.push("show");
    return Promise.resolve();
  }),
  setPosition: vi.fn(() => {
    calls.push("move");
    return Promise.resolve();
  }),
  outerPosition: vi.fn(() => Promise.resolve({ x: 120, y: 240 })),
  outerSize: vi.fn(() => Promise.resolve({ width: 332, height: 128 })),
  scaleFactor: vi.fn(() => Promise.resolve(1)),
  onMoved: vi.fn((cb: (e: { payload: { x: number; y: number } }) => void) => {
    onMove = cb;
    return Promise.resolve(() => {});
  }),
  onResized: vi.fn((cb: () => void) => {
    onResize = cb;
    return Promise.resolve(() => {});
  }),
};

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => win,
  PhysicalPosition: class {
    constructor(
      public x: number,
      public y: number,
    ) {}
  },
  PhysicalSize: class {
    constructor(
      public width: number,
      public height: number,
    ) {}
  },
}));

/** jsdom measures nothing, so every box is this. */
HTMLElement.prototype.getBoundingClientRect = () =>
  ({
    width: 300,
    height: 100,
    top: 0,
    left: 0,
    right: 300,
    bottom: 100,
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

/** Starts the piece for `section`, as its window's root does. */
function show(section: Section) {
  return render(<SectionWindow section={section} />);
}

afterEach(() => {
  cleanup();
  stop();
  calls = [];
  onMove = undefined;
  onResize = undefined;
  recheck = undefined;
  useUi.setState({ windowAt: null, windowSize: null });
  vi.clearAllMocks();
});

test("a piece draws its own section's tiles and none of another's", async () => {
  show("Inventory");
  expect(await screen.findByRole("img", { name: "Bombs" })).toBeTruthy();
  expect(screen.queryByRole("img", { name: "Sun's Song" })).toBeNull();
  // No layout toolbar: the Items tab is where a section gets moved.
  expect(screen.queryByRole("toolbar")).toBeNull();
  expect(document.body.style.background).toContain("0, 255, 0");
});

test("a section hidden from the grid keeps its piece", async () => {
  show("Songs");
  expect(await screen.findByRole("img", { name: "Sun's Song" })).toBeTruthy();
});

test("a piece follows the Section titles setting", async () => {
  show("Inventory");
  await screen.findByRole("heading", { name: "Inventory" });
  act(() => useItems.setPath("options.titles", false));
  expect(screen.queryByRole("heading", { name: "Inventory" })).toBeNull();
  expect(screen.getByRole("region", { name: "Inventory" })).toBeTruthy();
});

test("the window bar names the section, not the tracker", async () => {
  show("Songs");
  await waitFor(() => expect(win.setTitle).toHaveBeenCalledWith("Songs"));
});

test("a saved spot moves the window before it shows", async () => {
  useUi.setPath("windowAt", { x: 300, y: 120 });
  show("Inventory");
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(win.setPosition).toHaveBeenCalledOnce();
  expect(win.setPosition).toHaveBeenCalledWith({ x: 300, y: 120 });
  expect(calls.indexOf("move")).toBeLessThan(calls.indexOf("show"));
});

test("with no saved spot it shows wherever the OS put it", async () => {
  show("Inventory");
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(win.setPosition).not.toHaveBeenCalled();
});

test("a spot that can't be set still shows the window", async () => {
  win.setPosition.mockImplementationOnce(() =>
    Promise.reject(new Error("gone")),
  );
  show("Inventory");
  await waitFor(() => expect(win.show).toHaveBeenCalled());
});

test("moving the piece saves where it landed", async () => {
  show("Inventory");
  await waitFor(() => expect(onMove).toBeTruthy());
  await act(async () => onMove?.({ payload: { x: 120, y: 240 } }));
  await waitFor(() =>
    expect(useUi.getState().windowAt).toEqual({ x: 120, y: 240 }),
  );
});

test("the window is the tiles plus what its own bar takes", async () => {
  show("Inventory");
  await waitFor(() => expect(recheck).toBeTruthy());
  await act(async () => recheck?.());
  // 300x100 of tiles, plus the 32x28 the window draws itself.
  expect(win.setSize).toHaveBeenCalledWith({ width: 332, height: 128 });
  // Snug isn't a size the user picked, so it isn't kept.
  expect(useUi.getState().windowSize).toBeNull();
});

test("a size bigger than the tiles stands", async () => {
  useUi.setPath("windowSize", { width: 900, height: 700 });
  show("Inventory");
  await waitFor(() => expect(win.setSize).toHaveBeenCalled());
  await act(async () => recheck?.());
  expect(win.setSize).toHaveBeenCalledWith({ width: 900, height: 700 });
  expect(win.setSize).not.toHaveBeenCalledWith({ width: 332, height: 128 });
});

test("dragging a piece bigger is kept", async () => {
  show("Inventory");
  await waitFor(() => expect(onResize).toBeTruthy());
  win.outerSize.mockImplementationOnce(() =>
    Promise.resolve({ width: 800, height: 600 }),
  );
  await act(async () => onResize?.());
  await waitFor(() =>
    expect(useUi.getState().windowSize).toEqual({ width: 800, height: 600 }),
  );
});

test("dragging a piece smaller than its tiles snaps it back and forgets the size", async () => {
  useUi.setPath("windowSize", { width: 400, height: 300 });
  show("Inventory");
  await waitFor(() => expect(onResize).toBeTruthy());
  win.setSize.mockClear();
  win.outerSize.mockImplementationOnce(() =>
    Promise.resolve({ width: 200, height: 100 }),
  );
  await act(async () => onResize?.());
  await waitFor(() =>
    expect(win.setSize).toHaveBeenCalledWith({ width: 332, height: 128 }),
  );
  expect(useUi.getState().windowSize).toBeNull();
});
