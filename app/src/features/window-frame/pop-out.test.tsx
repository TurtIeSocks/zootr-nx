import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Frame, OnGame, PopShape } from "@/bindings";
import { PopOut } from "@/features/window-frame/pop-out";
import { SETTLES_MS } from "@/features/window-frame/use-window-frame";
import { POP, useUi } from "@/stores/ui";
import { Menu, shownItem } from "@/test/native-menu";

/** What the window was asked to do, in the order it was asked. */
let calls: string[] = [];
let onMove: (() => void) | undefined;
let onResize: (() => void) | undefined;
let onGame: ((e: { payload: Frame | null }) => void) | undefined;
let onArranging: ((e: { payload: boolean }) => void) | undefined;
let onHovered:
  | ((e: { payload: { label: string; on: boolean } }) => void)
  | undefined;
/** Where an overlay with no spot was put on the game. */
let putOn: OnGame | null = null;
/** The spot the app keeps for a drag while arranging, or null. */
let spot: OnGame | null = null;
/** Where the game's window is, as the backend last saw it. */
let game: Frame | null = null;
/** Why the game's modes can't work, or null when they can. */
let refused: string | null = null;
/** Why nothing shows beside the game, or null where it can. */
let beside: string | null = null;
/** Whether the page shows over the game without its window. */
/** The mode the window needs another kind of window for, if any. */
let reopenFor: string | null = null;

const GAME: Frame = { x: 100, y: 100, width: 1280, height: 720 };

const popOutShape = vi.fn((s: PopShape) => {
  calls.push("shape");
  const reopen = s.mode === reopenFor;
  return Promise.resolve({
    status: "ok",
    data: { reopen, game: reopen ? null : game, on: putOn },
  });
});
const popOutTyping = vi.fn((_: boolean) =>
  Promise.resolve({ status: "ok", data: null }),
);
const overlayArrange = vi.fn((_: boolean) => Promise.resolve());
const popOutMenu = vi.fn((_: boolean) =>
  Promise.resolve({ status: "ok", data: null }),
);
const popOutReopen = vi.fn(() => {
  calls.push("reopen");
  return Promise.resolve({ status: "ok", data: null });
});

vi.mock("@/bindings", () => ({
  FLOAT_BAR: 28,
  commands: {
    popOutShape: (s: PopShape) => popOutShape(s),
    popOutReopen: () => popOutReopen(),
    popOutTyping: (t: boolean) => popOutTyping(t),
    modesRefused: () => Promise.resolve({ game: refused, beside }),
    overlayArranging: () => Promise.resolve(false),
    overlayArrange: (on: boolean) => overlayArrange(on),
    overlaySpot: () => Promise.resolve(spot),
    popOutMenu: (open: boolean) => popOutMenu(open),
  },
  events: {
    arranging: {
      // Every listener hears it, as the app's event reaches them all.
      listen: (cb: (e: { payload: boolean }) => void) => {
        const was = onArranging;
        onArranging = (e) => {
          was?.(e);
          cb(e);
        };
        return Promise.resolve(() => {});
      },
    },
    hovered: {
      listen: (
        cb: (e: { payload: { label: string; on: boolean } }) => void,
      ) => {
        onHovered = cb;
        return Promise.resolve(() => {});
      },
    },
    gameFrame: {
      listen: (cb: (e: { payload: Frame | null }) => void) => {
        onGame = cb;
        return Promise.resolve(() => {});
      },
    },
  },
}));

const win = {
  label: "map",
  show: vi.fn(() => {
    calls.push("show");
    return Promise.resolve();
  }),
  setPosition: vi.fn(() => {
    calls.push("move");
    return Promise.resolve();
  }),
  close: vi.fn(() => Promise.resolve()),
  startDragging: vi.fn(() => Promise.resolve()),
  startResizeDragging: vi.fn((_: string) => Promise.resolve()),
  outerPosition: vi.fn(() => Promise.resolve({ x: 120, y: 240 })),
  outerSize: vi.fn(() => Promise.resolve({ width: 640, height: 480 })),
  onMoved: vi.fn((cb: () => void) => {
    onMove = cb;
    return Promise.resolve(() => {});
  }),
  onResized: vi.fn((cb: () => void) => {
    onResize = cb;
    return Promise.resolve(() => {});
  }),
};

vi.mock("@tauri-apps/api/menu", () => import("@/test/native-menu"));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => win,
  PhysicalPosition: class {
    constructor(
      public x: number,
      public y: number,
    ) {}
  },
}));

/** A pop out holding a line of text, shown as its window's root does. */
function show(fits = false) {
  return render(
    <PopOut title="Map" fits={fits}>
      <p>The map</p>
    </PopOut>,
  );
}

/** The shape the window was last given. */
const lastShape = () => popOutShape.mock.calls.at(-1)?.[0];

/** Opens the right-click menu and waits for it to show. */
async function openMenu() {
  fireEvent.contextMenu(screen.getByText("The map"));
  await waitFor(() => expect(Menu.new).toHaveBeenCalled());
  await act(async () => {});
}

/** Opens the right-click menu and picks `name`. */
async function pick(name: string) {
  await openMenu();
  act(() => shownItem(name).action?.());
}

beforeEach(() => {
  useUi.setState({
    windowAt: null,
    windowSize: null,
    pop: { ...POP, mode: "window", side: "right", collapsed: false },
  });
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  calls = [];
  onMove = onResize = onGame = onArranging = onHovered = undefined;
  game = null;
  putOn = spot = null;
  refused = null;
  beside = null;
  reopenFor = null;
  vi.clearAllMocks();
});

test("a saved spot moves the window, then it's shaped, then it shows", async () => {
  useUi.setPath("windowAt", { x: 300, y: 120 });
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(win.setPosition).toHaveBeenCalledWith({ x: 300, y: 120 });
  expect(calls).toEqual(["move", "shape", "show"]);
});

test("with no saved spot it shows wherever the OS put it", async () => {
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(win.setPosition).not.toHaveBeenCalled();
});

test("a spot that can't be set still shows the window", async () => {
  useUi.setPath("windowAt", { x: 300, y: 120 });
  win.setPosition.mockImplementationOnce(() =>
    Promise.reject(new Error("gone")),
  );
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
});

test("a window that can't be shaped still shows", async () => {
  popOutShape.mockImplementationOnce(() =>
    Promise.resolve({ status: "error", error: "gone" } as never),
  );
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
});

test("moving the window saves where it landed", async () => {
  show();
  await waitFor(() => expect(onMove).toBeTruthy());
  await act(async () => onMove?.());
  expect(useUi.getState().windowAt).toEqual({ x: 120, y: 240 });
});

test("it opens at the size it last had", async () => {
  useUi.setPath("windowSize", { width: 800, height: 600 });
  show();
  await waitFor(() => expect(popOutShape).toHaveBeenCalled());
  expect(lastShape()).toEqual({
    mode: "window",
    side: "right",
    collapsed: false,
    size: [800, 600],
    overlay: {
      on: null,
      show: "always",
      in_play: true,
      clicks: true,
      fits: false,
    },
  });
});

test("resizing the window keeps its size, unless it fits what it draws", async () => {
  show();
  await waitFor(() => expect(onResize).toBeTruthy());
  await act(async () => onResize?.());
  expect(useUi.getState().windowSize).toEqual({ width: 640, height: 480 });

  cleanup();
  onResize = undefined;
  useUi.setPath("windowSize", null);
  show(true);
  await waitFor(() => expect(win.onMoved).toHaveBeenCalledTimes(2));
  expect(onResize).toBeUndefined();
});

test("a window has the system's bar, a floating one its own", async () => {
  show();
  expect(screen.queryByRole("button", { name: "Collapse" })).toBeNull();
  await pick("Floating");
  expect(screen.getByText("Map")).toBeTruthy();
  await waitFor(() => expect(lastShape()?.mode).toBe("floating"));
});

test("collapsing leaves the bar alone and keeps the open size", async () => {
  useUi.setPath("pop.mode", "floating");
  show();
  await waitFor(() => expect(onResize).toBeTruthy());
  fireEvent.click(screen.getByRole("button", { name: "Collapse" }));
  await waitFor(() => expect(lastShape()?.collapsed).toBe(true));
  expect(screen.getByText("The map").parentElement?.className).toContain(
    "hidden",
  );
  // The shrink to the bar is no size to come back to.
  await act(async () => onResize?.());
  expect(useUi.getState().windowSize).toBeNull();

  fireEvent.doubleClick(screen.getByText("Map"));
  await waitFor(() => expect(lastShape()?.collapsed).toBe(false));
});

test("a window collapsed while floating opens as a window", async () => {
  useUi.setPath("pop", {
    ...POP,
    mode: "floating",
    side: "right",
    collapsed: true,
  });
  show();
  await pick("Window");
  await waitFor(() =>
    expect(lastShape()).toMatchObject({ mode: "window", collapsed: false }),
  );
  expect(screen.getByText("The map").parentElement?.className).not.toContain(
    "hidden",
  );
});

test("docking picks the side and waits for the game until it's seen", async () => {
  show();
  await pick("Left of the game");
  await waitFor(() =>
    expect(lastShape()).toMatchObject({ mode: "docked", side: "left" }),
  );
  expect(await screen.findByText(/Waiting for the game/)).toBeTruthy();
  await waitFor(() => expect(onGame).toBeTruthy());
  act(() => onGame?.({ payload: GAME }));
  expect(screen.queryByText(/Waiting for the game/)).toBeNull();
});

test("a docked window opens beside a game already seen", async () => {
  game = GAME;
  useUi.setPath("pop", {
    ...POP,
    mode: "docked",
    side: "right",
    collapsed: false,
  });
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(screen.queryByText(/Waiting for the game/)).toBeNull();
});

test("a docked window goes where the game says, not where it last sat", async () => {
  useUi.setState({
    windowAt: { x: 300, y: 120 },
    pop: { ...POP, mode: "docked", side: "right", collapsed: false },
  });
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(win.setPosition).not.toHaveBeenCalled();
  await act(async () => onMove?.());
  expect(useUi.getState().windowAt).toEqual({ x: 300, y: 120 });
});

test("dragging a docked window's bar floats it", async () => {
  useUi.setPath("pop", {
    ...POP,
    mode: "docked",
    side: "right",
    collapsed: false,
  });
  show();
  fireEvent.mouseDown(await screen.findByText("Map"), { button: 0 });
  expect(useUi.getState().pop.mode).toBe("floating");
  expect(win.startDragging).toHaveBeenCalled();
});

test("where docking can't work, its submenu says why and can't be opened", async () => {
  refused = "Docking finds the game's window on the Mac only, so far";
  show();
  await openMenu();
  expect(shownItem(refused).enabled).toBe(false);
  expect(shownItem("Docked").enabled).toBe(false);
});

test("the menu checks the mode the window is in", async () => {
  useUi.setPath("pop", {
    ...POP,
    mode: "docked",
    side: "top",
    collapsed: false,
  });
  show();
  await openMenu();
  expect(shownItem("Above the game").checked).toBe(true);
  expect(shownItem("Floating").checked).toBe(false);
  expect(shownItem("Docked").enabled).toBe(true);
  expect(shownItem("Docked").items?.map((i) => i.text)).toEqual([
    "Left of the game",
    "Right of the game",
    "Above the game",
    "Below the game",
  ]);
});

test("the menu's Close closes the pop out, in any mode", async () => {
  useUi.setPath("pop.mode", "overlay");
  show();
  await openMenu();
  act(() => shownItem("Close").action?.());
  expect(win.close).toHaveBeenCalled();
});

test("the menu says it's open while it shows, so it opens over a fullscreen game", async () => {
  show();
  await openMenu();
  expect(popOutMenu.mock.calls).toEqual([[true], [false]]);
});

test("the bar's mode button opens the same menu", async () => {
  useUi.setPath("pop.mode", "floating");
  show();
  fireEvent.click(screen.getByRole("button", { name: "Window mode" }));
  await waitFor(() => expect(Menu.new).toHaveBeenCalled());
  await act(async () => {});
  act(() => shownItem("Window").action?.());
  expect(useUi.getState().pop.mode).toBe("window");
});

test("a mode this window can't take opens it again, from the saved view", async () => {
  reopenFor = "floating";
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  await pick("Floating");
  await waitFor(() => expect(popOutReopen).toHaveBeenCalled());
  expect(calls.slice(-2)).toEqual(["shape", "reopen"]);
  expect(useUi.getState().pop.mode).toBe("floating");
});

test("a window opened only to be opened again never shows", async () => {
  reopenFor = "window";
  show();
  await waitFor(() => expect(popOutReopen).toHaveBeenCalled());
  await act(async () => {});
  expect(win.show).not.toHaveBeenCalled();
});

test("an overlay leaves showing itself to the game's watch", async () => {
  useUi.setPath("pop.mode", "overlay");
  show();
  await waitFor(() => expect(popOutShape).toHaveBeenCalled());
  await act(async () => {});
  expect(win.show).not.toHaveBeenCalled();
});

test("an overlay that can't be shaped still shows", async () => {
  popOutShape.mockResolvedValueOnce({ status: "error", error: "no" } as never);
  useUi.setPath("pop.mode", "overlay");
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
});

test("a floating window asks for key only while a field has focus", async () => {
  useUi.setPath("pop.mode", "floating");
  render(
    <PopOut title="Map">
      <input aria-label="Search" />
      <button type="button">Go</button>
    </PopOut>,
  );
  fireEvent.pointerDown(screen.getByRole("button", { name: "Go" }));
  expect(popOutTyping).not.toHaveBeenCalled();

  const search = screen.getByRole("textbox", { name: "Search" });
  fireEvent.pointerDown(search);
  act(() => search.focus());
  expect(popOutTyping.mock.calls).toEqual([[true]]);

  act(() => screen.getByRole("button", { name: "Go" }).focus());
  await waitFor(() =>
    expect(popOutTyping.mock.calls).toEqual([[true], [false]]),
  );
});

test("key gone to the game ends the typing", async () => {
  useUi.setPath("pop.mode", "floating");
  render(
    <PopOut title="Map">
      <input aria-label="Search" />
    </PopOut>,
  );
  const search = screen.getByRole("textbox", { name: "Search" });
  fireEvent.pointerDown(search);
  act(() => search.focus());
  fireEvent.blur(window);
  expect(popOutTyping.mock.calls).toEqual([[true], [false]]);
});

test("a window never asks about key", async () => {
  render(
    <PopOut title="Map">
      <input aria-label="Search" />
    </PopOut>,
  );
  const search = screen.getByRole("textbox", { name: "Search" });
  fireEvent.pointerDown(search);
  act(() => search.focus());
  act(() => search.blur());
  await new Promise((r) => setTimeout(r));
  expect(popOutTyping).not.toHaveBeenCalled();
});

test("the bar's close closes the window", async () => {
  useUi.setPath("pop.mode", "floating");
  show();
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(win.close).toHaveBeenCalled();
});

const ON: OnGame = { x: 0.75, y: 0.05, width: 0.2, height: 0.3 };

test("an overlay keeps where the game put it, and has no bar till arranged", async () => {
  game = GAME;
  putOn = ON;
  useUi.setPath("windowAt", { x: 300, y: 120 });
  useUi.setPath("pop.mode", "overlay");
  show();
  await waitFor(() => expect(useUi.getState().pop.on).toEqual(ON));
  // The game places it, so its floating spot isn't used.
  expect(win.setPosition).not.toHaveBeenCalled();
  expect(screen.queryByRole("button", { name: "Window mode" })).toBeNull();

  await waitFor(() => expect(onArranging).toBeTruthy());
  act(() => onArranging?.({ payload: true }));
  expect(screen.getByRole("button", { name: "Window mode" })).toBeTruthy();
  // It has nothing to collapse to.
  expect(screen.queryByRole("button", { name: "Collapse" })).toBeNull();
  // Its edges and corners resize it, and show that they do.
  const corner = document.querySelector('[data-edge="SouthEast"]');
  fireEvent.pointerDown(corner as Element, { button: 0 });
  expect(win.startResizeDragging).toHaveBeenCalledWith("SouthEast");
  // An edge of the game it's stuck to shows as a bar.
  expect(document.querySelector("[data-stuck]")).toBeNull();
  act(() => useUi.setPath("pop.on", { ...ON, snap_x: "start" }));
  expect(document.querySelectorAll("[data-stuck]")).toHaveLength(1);
  act(() => onArranging?.({ payload: false }));
  expect(document.querySelector("[data-edge]")).toBeNull();
});

test("an overlay moved while arranging keeps its spot on the game, not a window's", async () => {
  useUi.setPath("pop.mode", "overlay");
  show();
  await waitFor(() => expect(onMove).toBeTruthy());
  spot = ON;
  await act(async () => onMove?.());
  expect(useUi.getState().pop.on).toEqual(ON);
  expect(useUi.getState().windowAt).toBeNull();
  // Moved by the game, not arranged: the app has no new spot.
  spot = null;
  useUi.setPath("pop.on", null);
  await act(async () => onResize?.());
  expect(useUi.getState().pop.on).toBeNull();
  expect(useUi.getState().windowSize).toBeNull();
});

test("an overlay made before the game was seen takes its spot once the game holds still", async () => {
  useUi.setPath("pop.mode", "overlay");
  show();
  await waitFor(() => expect(onGame).toBeTruthy());
  expect(useUi.getState().pop.on).toBeNull();
  spot = ON;
  vi.useFakeTimers();
  // The game's window slides in: no spot while it moves.
  act(() => onGame?.({ payload: { ...GAME, x: 900 } }));
  await act(async () => vi.advanceTimersByTime(SETTLES_MS / 2));
  act(() => onGame?.({ payload: GAME }));
  await act(async () => vi.advanceTimersByTime(SETTLES_MS / 2));
  expect(useUi.getState().pop.on).toBeNull();
  await act(async () => vi.advanceTimersByTime(SETTLES_MS));
  expect(useUi.getState().pop.on).toEqual(ON);
  // A spot it has already isn't asked for again.
  spot = { ...ON, x: 0.5 };
  act(() => onGame?.({ payload: GAME }));
  await act(async () => vi.advanceTimersByTime(SETTLES_MS * 2));
  expect(useUi.getState().pop.on).toEqual(ON);
});

test("an overlay's menu arranges it and says when it shows", async () => {
  useUi.setPath("pop.mode", "overlay");
  show();
  await openMenu();
  expect(shownItem("Overlay on the game").checked).toBe(true);
  act(() => shownItem("Arrange overlays").action?.());
  expect(overlayArrange).toHaveBeenCalledWith(true);
  const shows = shownItem("Shows") as { items: { text: string }[] };
  expect(shows.items.map((i) => i.text)).toContain(
    "Left stick click toggles it",
  );
  expect(shownItem("Takes clicks").checked).toBe(true);
});

test("a map shows only during play, until it's picked otherwise", async () => {
  useUi.setPath("pop.mode", "overlay");
  show();
  await waitFor(() => expect(lastShape()?.overlay.in_play).toBe(true));
  await openMenu();
  expect(shownItem("Only during play").checked).toBe(true);
  act(() => shownItem("Only during play").action?.());
  await waitFor(() => expect(lastShape()?.overlay.in_play).toBe(false));
});

test("the dev panel shows out of play too", async () => {
  win.label = "dev";
  try {
    useUi.setPath("pop.mode", "overlay");
    show();
    await waitFor(() => expect(lastShape()?.overlay.in_play).toBe(false));
  } finally {
    win.label = "map";
  }
});

test("the game's modes can't be picked without the game's window", async () => {
  refused = "Docking finds the game's window on the Mac only, so far";
  show();
  await openMenu();
  expect(shownItem("Overlay on the game").enabled).toBe(false);
  expect(() => shownItem("Arrange overlays")).toThrow();
});

test("where one window shows at a time, only Window and Overlay can be picked", async () => {
  beside = "Game mode shows one window at a time";
  useUi.setPath("pop.mode", "overlay");
  show();
  await openMenu();
  expect(shownItem(beside).enabled).toBe(false);
  expect(shownItem("Floating").enabled).toBe(false);
  expect(shownItem("Docked").enabled).toBe(false);
  expect(shownItem("Arrange overlays").enabled).toBe(false);
  expect(shownItem("Overlay on the game").enabled).toBe(true);
});

test("a look paints the page, fades it and scales what it holds", async () => {
  useUi.setPath("pop.mode", "floating");
  useUi.setPath("pop.look", {
    background: "#00b140",
    opacity: 0.6,
    scale: 1.5,
    controls: "fade",
  });
  show();
  const page = screen.getByText("The map").parentElement as HTMLElement;
  const root = page.parentElement as HTMLElement;
  expect(root.style.background).toBe("rgb(0, 177, 64)");
  // The page's own backdrop gives way to it.
  expect(root.style.getPropertyValue("--backdrop")).toBe("transparent");
  expect(root.style.opacity).toBe("0.6");
  expect(page.style.zoom).toBe("1.5");
  // A map's controls fade until the cursor is over it, by CSS.
  expect(root.dataset.controls).toBe("fade");
  // The window is see-through, so only the page's own paint shows.
  expect(document.body.style.backgroundColor).toBe("transparent");
});

test("the menu's look picks the background", async () => {
  show();
  await openMenu();
  const look = shownItem("Look") as {
    items: { text: string; items: { text: string; action: () => void }[] }[];
  };
  const background = look.items.find((i) => i.text === "Background");
  act(() => background?.items.find((i) => i.text === "Transparent")?.action());
  expect(useUi.getState().pop.look.background).toBe("transparent");
});

test("a map's look can fade its controls, and only a map's", async () => {
  show();
  await openMenu();
  act(() => shownItem("Fade until hovered").action?.());
  expect(useUi.getState().pop.look.controls).toBe("fade");
  win.label = "dev";
  try {
    await openMenu();
    expect(() => shownItem("Controls")).toThrow();
  } finally {
    win.label = "map";
  }
});

test("an overlay is hovered as the app says, not as the page thinks", async () => {
  const { container } = show();
  const root = container.firstElementChild as HTMLElement;
  // Off the game, the page's own :hover works.
  expect(root.dataset.hover).toBeUndefined();
  useUi.setPath("pop.mode", "overlay");
  await waitFor(() => expect(onHovered).toBeTruthy());
  expect(root.dataset.hover).toBe("false");
  act(() => onHovered?.({ payload: { label: "dev", on: true } }));
  expect(root.dataset.hover).toBe("false");
  act(() => onHovered?.({ payload: { label: "map", on: true } }));
  expect(root.dataset.hover).toBe("true");
});
