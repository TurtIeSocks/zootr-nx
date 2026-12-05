import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Frame, PopShape } from "@/bindings";
import { PopOut } from "@/pop-out/pop-out";
import { useUi } from "@/stores/ui";
import { Menu, shownItem } from "@/test/native-menu";

/** What the window was asked to do, in the order it was asked. */
let calls: string[] = [];
let onMove: (() => void) | undefined;
let onResize: (() => void) | undefined;
let onGame: ((e: { payload: Frame | null }) => void) | undefined;
/** Where the game's window is, as the backend last saw it. */
let game: Frame | null = null;
/** Why docking can't work, or null when it can. */
let refused: string | null = null;
/** The mode the window needs another kind of window for, if any. */
let reopenFor: string | null = null;

const GAME: Frame = { x: 100, y: 100, width: 1280, height: 720 };

const popOutShape = vi.fn((s: PopShape) => {
  calls.push("shape");
  const reopen = s.mode === reopenFor;
  return Promise.resolve({
    status: "ok",
    data: { reopen, game: reopen ? null : game },
  });
});
const popOutTyping = vi.fn((_: boolean) =>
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
    dockRefused: () => Promise.resolve(refused),
  },
  events: {
    gameFrame: {
      listen: (cb: (e: { payload: Frame | null }) => void) => {
        onGame = cb;
        return Promise.resolve(() => {});
      },
    },
  },
}));

const win = {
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
    pop: { mode: "window", side: "right", collapsed: false },
  });
});

afterEach(() => {
  cleanup();
  calls = [];
  onMove = onResize = onGame = undefined;
  game = null;
  refused = null;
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
  useUi.setPath("pop", { mode: "floating", side: "right", collapsed: true });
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
  useUi.setPath("pop", { mode: "docked", side: "right", collapsed: false });
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(screen.queryByText(/Waiting for the game/)).toBeNull();
});

test("a docked window goes where the game says, not where it last sat", async () => {
  useUi.setState({
    windowAt: { x: 300, y: 120 },
    pop: { mode: "docked", side: "right", collapsed: false },
  });
  show();
  await waitFor(() => expect(win.show).toHaveBeenCalled());
  expect(win.setPosition).not.toHaveBeenCalled();
  await act(async () => onMove?.());
  expect(useUi.getState().windowAt).toEqual({ x: 300, y: 120 });
});

test("dragging a docked window's bar floats it", async () => {
  useUi.setPath("pop", { mode: "docked", side: "right", collapsed: false });
  show();
  fireEvent.mouseDown(await screen.findByText("Map"), { button: 0 });
  expect(useUi.getState().pop.mode).toBe("floating");
  expect(win.startDragging).toHaveBeenCalled();
});

test("where docking can't work, its sides say why and can't be picked", async () => {
  refused = "Docking finds the game's window on the Mac only, so far";
  show();
  await openMenu();
  expect(shownItem(refused).enabled).toBe(false);
  expect(shownItem("Left of the game").enabled).toBe(false);
});

test("the menu checks the mode the window is in", async () => {
  useUi.setPath("pop", { mode: "docked", side: "top", collapsed: false });
  show();
  await openMenu();
  expect(shownItem("Above the game").checked).toBe(true);
  expect(shownItem("Floating").checked).toBe(false);
  expect(shownItem("Left of the game").enabled).toBe(true);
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
