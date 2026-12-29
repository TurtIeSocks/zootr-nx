import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Cell, ItemsState, Section } from "@/bindings";
import { SectionWindow } from "@/routes/pop-out/section-window/section-window";
import { stop, useItems } from "@/stores/items";
import { POP, useUi } from "@/stores/ui";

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
  run: null,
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
  goals: [],
  dogs: [],
  game_art: false,
} as ItemsState;

/** How many times the window drew its section's box. */
const frame = vi.hoisted(() => ({ draws: 0 }));

vi.mock("@/features/tracker", async (actual) => {
  const real = await actual<typeof import("@/features/tracker")>();
  return {
    ...real,
    GridSection: (props: Parameters<typeof real.GridSection>[0]) => {
      frame.draws += 1;
      return <real.GridSection {...props} />;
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

/** The handler and the re-check the piece subscribed. */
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
  label: "section-fake",
  setTitle: vi.fn(() => Promise.resolve()),
  setSize: vi.fn(() => Promise.resolve()),
  outerSize: vi.fn(() => Promise.resolve({ width: 332, height: 128 })),
  scaleFactor: vi.fn(() => Promise.resolve(1)),
  onResized: vi.fn((cb: () => void) => {
    onResize = cb;
    return Promise.resolve(() => {});
  }),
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
  onResize = undefined;
  recheck = undefined;
  useUi.setState({
    windowAt: null,
    windowSize: null,
    pop: { ...POP, mode: "window", side: "right", collapsed: false },
  });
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

test("the background is painted once, on the body when the look shows it", async () => {
  const { container } = show("Inventory");
  await screen.findByRole("img", { name: "Bombs" });
  const box = container.firstElementChild as HTMLElement;
  // The theme's look covers the body, so the box paints it.
  expect(box.style.background).toContain("0, 255, 0");

  // A Transparent look shows the body, which carries it alone: a second
  // layer would deepen a see-through color.
  act(() => {
    const { pop } = useUi.getState();
    useUi.setState({
      pop: { ...pop, look: { ...pop.look, background: "transparent" } },
    });
  });
  expect(box.style.background).toBe("");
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
  await waitFor(() => expect(recheck).toBeTruthy());
  await act(async () => recheck?.());
  expect(win.setSize).not.toHaveBeenCalled();
});

test("a floating piece makes room for its bar", async () => {
  useUi.setPath("pop.mode", "floating");
  show("Inventory");
  await waitFor(() => expect(recheck).toBeTruthy());
  await act(async () => recheck?.());
  // The tiles, the window's own 32x28, and the page's bar on top.
  expect(win.setSize).toHaveBeenCalledWith({ width: 332, height: 156 });
});

test("a collapsed piece doesn't fit itself to its hidden tiles", async () => {
  useUi.setPath("pop", {
    ...POP,
    mode: "floating",
    side: "right",
    collapsed: true,
  });
  show("Inventory");
  await waitFor(() => expect(recheck).toBeTruthy());
  await act(async () => recheck?.());
  await act(async () => onResize?.());
  expect(win.setSize).not.toHaveBeenCalled();
  expect(useUi.getState().windowSize).toBeNull();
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

test("a piece the display won't grow is not asked again", async () => {
  useUi.setPath("windowSize", { width: 400, height: 300 });
  show("Inventory");
  await waitFor(() => expect(onResize).toBeTruthy());
  win.setSize.mockClear();
  // The display answers the snap-back with a window still short of its
  // tiles. The first ask is the drag; the second is the same refusal, and
  // re-asking for a size the window just turned down is the loop.
  win.outerSize.mockImplementationOnce(() =>
    Promise.resolve({ width: 200, height: 100 }),
  );
  await act(async () => onResize?.());
  await waitFor(() =>
    expect(win.setSize).toHaveBeenCalledWith({ width: 332, height: 128 }),
  );
  win.setSize.mockClear();
  win.outerSize.mockImplementationOnce(() =>
    Promise.resolve({ width: 200, height: 100 }),
  );
  await act(async () => onResize?.());
  expect(win.setSize).not.toHaveBeenCalled();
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

test("a change of the pop out's collapsed state doesn't draw the piece's frame", async () => {
  render(<SectionWindow section="Inventory" />);
  await screen.findByRole("img", { name: "Bombs" });
  const before = frame.draws;
  act(() => {
    useUi.setState({ pop: { ...POP, mode: "window", collapsed: true } });
  });
  expect(frame.draws).toBe(before);
});
