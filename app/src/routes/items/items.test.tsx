import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Cell, ItemsState, Section, TrackerOptions } from "@/bindings";
import { Items } from "@/routes/items/items";
import { TrackerWindow } from "@/routes/pop-out/tracker-window/tracker-window";
import { init, stop, useItems } from "@/stores/items";
import { useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";
import { toasted } from "@/test/toasts";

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

/** How many veil layers a tile lays over its icon. */
const veils = (tile: HTMLElement) =>
  tile.querySelectorAll(":scope > [aria-hidden]").length;

const backend = {
  listeners: [] as ((e: { payload: ItemsState }) => void)[],
  state: {
    run: null,
    cells: [
      cell("Bombs", { count: 20 }),
      cell("Hammer", { tier: 0 }),
      cell("Bomb Bag", { section: "Upgrades", tier: 2, tiers: 3 }),
      cell("Sun's Song", { section: "Songs" }),
    ],
    options: {
      size: "Medium",
      background: "#00ff00",
      sections: [
        { section: "Inventory", column: 1, width: 2, shown: true },
        { section: "Upgrades", column: 1, width: 1, shown: true },
        { section: "Songs", column: 1, width: 1, shown: false },
      ],
    },
    goals: [],
    dogs: [],
    game_art: true,
  } as ItemsState,
  /** Resolves the icon build. Tests that don't care get it built already. */
  icons: Promise.resolve({ status: "ok", data: null }) as Promise<unknown>,
  /** The icon build command, for tests that count its calls. */
  build: (): Promise<unknown> => backend.icons,
  /** Why popping out fails, if it does. */
  popOutFail: undefined as string | undefined,
  /** Why loading the state fails, if it does. */
  loadFail: undefined as string | undefined,
  send(payload: ItemsState) {
    act(() => {
      for (const l of backend.listeners) l({ payload });
    });
  },
};

const itemsOptions = vi.fn((_o: TrackerOptions) =>
  Promise.resolve({ status: "ok", data: null }),
);

/** What each pop out was asked for: a section, or null for the whole grid. */
const itemsPopOut = vi.fn((_section: Section | null) =>
  Promise.resolve(
    backend.popOutFail
      ? { status: "error", error: backend.popOutFail }
      : { status: "ok", data: null },
  ),
);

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
      Promise.resolve(
        backend.loadFail
          ? { status: "error", error: backend.loadFail }
          : { status: "ok", data: backend.state },
      ),
    itemsOptions: (o: TrackerOptions) => itemsOptions(o),
    itemsPopOut: (section: Section | null) => itemsPopOut(section),
    itemsIcons: () => backend.build(),
  },
}));

const setSize = vi.fn();
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    setSize,
    scaleFactor: () => Promise.resolve(1),
    outerSize: () => Promise.resolve({ width: 332, height: 128 }),
  }),
  PhysicalSize: class {
    constructor(
      public width: number,
      public height: number,
    ) {}
  },
}));

/** Starts the store, as the app does, then renders the Items tab. */
function showItems() {
  void init();
  return render(<Items />);
}

/** The fixtures a test may swap, put back after it. */
let was: Pick<typeof backend, "state" | "icons" | "build">;

beforeEach(() => {
  was = { state: backend.state, icons: backend.icons, build: backend.build };
});

afterEach(() => {
  cleanup();
  stop();
  Object.assign(backend, was);
  backend.listeners = [];
  backend.popOutFail = undefined;
  backend.loadFail = undefined;
  itemsOptions.mockClear();
  itemsPopOut.mockClear();
});

test("opening the tab loads again after a failed load at startup", async () => {
  useItems.setState({ loaded: false, error: undefined });
  backend.loadFail = "renaming history.json";
  void init();
  await waitFor(() =>
    expect(useItems.getState().error).toBe("renaming history.json"),
  );
  backend.loadFail = undefined;
  render(<Items />);
  expect(await screen.findByRole("region", { name: "Inventory" })).toBeTruthy();
  expect(screen.queryByText("renaming history.json")).toBeNull();
});

test("hidden sections stay hidden", async () => {
  showItems();
  expect(await screen.findByRole("region", { name: "Inventory" })).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Songs" })).toBeNull();
});

test("in a run, a grid for another run, the one playing, is dropped", async () => {
  useRoute.setPath("run", "fake-run");
  backend.state = { ...backend.state, run: "fake-run" };
  showItems();
  await screen.findByRole("img", { name: "Hammer (missing)" });
  const held = { ...cell("Hammer"), tier: 1 };
  const other = backend.state.cells.map((c) =>
    c.label === "Hammer" ? held : c,
  );
  backend.send({ ...backend.state, run: "other-run", cells: other });
  expect(screen.getByRole("img", { name: "Hammer (missing)" })).toBeTruthy();
  backend.send({ ...backend.state, cells: other });
  expect(screen.getByRole("img", { name: "Hammer" })).toBeTruthy();
  useRoute.setPath("run", null);
});

test("an agent's run is its grid alone, whatever plays", async () => {
  useRoute.setPath("boot", "fake-boot");
  showItems();
  await screen.findByRole("img", { name: "Hammer (missing)" });
  expect(screen.queryByRole("button", { name: "Pop Out" })).toBeNull();
  expect(screen.queryByText("Layout")).toBeNull();
  expect(screen.queryAllByRole("button")).toHaveLength(0);
  backend.send({ ...backend.state, cells: [cell("Hammer")] });
  expect(screen.getByRole("img", { name: "Hammer (missing)" })).toBeTruthy();
  useRoute.setPath("boot", null);
});

test("missing items are grey, held ones show counts and tiers", async () => {
  showItems();
  const missing = await screen.findByRole("img", { name: "Hammer (missing)" });
  // Opaque and veiled, so a color key on the background leaves it whole.
  expect(missing.className).not.toMatch(/opacity-\d/);
  expect(missing.querySelector("img")?.className).toContain("grayscale");
  expect(veils(missing)).toBe(1);
  const bombs = screen.getByRole("img", { name: "Bombs" });
  expect(bombs.querySelector("img")?.className).not.toContain("grayscale");
  expect(veils(bombs)).toBe(0);
  expect(within(bombs).getByText("20")).toBeTruthy();
  const bag = screen.getByRole("img", { name: "Bomb Bag" });
  expect(within(bag).getByText("2")).toBeTruthy();
});

test("missing items take the color picked for them", async () => {
  backend.state = {
    ...backend.state,
    options: { ...backend.state.options, missing: "#123456" },
  };
  showItems();
  const missing = await screen.findByRole("img", { name: "Hammer (missing)" });
  const layer = missing.querySelector<HTMLElement>(
    ":scope > [aria-hidden] > span",
  );
  expect(layer?.style.background).toContain("rgb(18, 52, 86)");
});

test("titles off leaves the sections unheaded but still named", async () => {
  backend.state = {
    ...backend.state,
    options: { ...backend.state.options, titles: false, gap: 0 },
  };
  showItems();
  const inventory = await screen.findByRole("region", { name: "Inventory" });
  expect(screen.queryByRole("heading", { name: "Inventory" })).toBeNull();
  const column = inventory.parentElement as HTMLElement;
  expect(column.style.gap).toBe("0px");
  expect((column.parentElement as HTMLElement).style.gap).toBe("0px");
});

test("the titles switch and spacing slider save the options", async () => {
  showItems();
  await screen.findByRole("region", { name: "Inventory" });
  expect(screen.getByRole("heading", { name: "Inventory" })).toBeTruthy();
  fireEvent.click(screen.getByRole("switch", { name: "Section titles" }));
  await waitFor(() =>
    expect(itemsOptions).toHaveBeenLastCalledWith(
      expect.objectContaining({ titles: false }),
    ),
  );
  fireEvent.change(screen.getByRole("slider", { name: /Spacing/ }), {
    target: { value: "4" },
  });
  await waitFor(() =>
    expect(itemsOptions).toHaveBeenLastCalledWith(
      expect.objectContaining({ gap: 4 }),
    ),
  );
});

test("a progressive Quest item shows its tier, as an upgrade does", async () => {
  backend.state = {
    ...backend.state,
    cells: [cell("Magic", { section: "Quest", tier: 1, tiers: 2 })],
    options: {
      ...backend.state.options,
      sections: [{ section: "Quest", column: 1, width: 1, shown: true }],
    },
  };
  showItems();
  const magic = await screen.findByRole("img", { name: "Magic" });
  expect(within(magic).getByText("1")).toBeTruthy();
});

test("a dungeon's row fills from the backend, names its dungeon and fades what it has no such item for", async () => {
  const dungeon = (label: string, patch: Partial<Cell> = {}) =>
    cell(label, { section: "Dungeons", ...patch });
  const state = (keys: number): ItemsState => ({
    run: null,
    cells: [
      dungeon("Deku Tree Small Keys", {
        tier: 0,
        tiers: 0,
        row: { short: "DT", name: "Deku Tree" },
      }),
      dungeon("Deku Tree Map"),
      dungeon("Forest Temple Small Keys", {
        tier: keys > 0 ? 1 : 0,
        count: keys,
        row: { short: "FoT", name: "Forest Temple" },
      }),
      dungeon("Forest Temple Boss Key", { tier: 0 }),
    ],
    options: {
      ...backend.state.options,
      sections: [{ section: "Dungeons", column: 1, width: 2, shown: true }],
    },
    goals: [],
    dogs: [],
    game_art: true,
  });
  backend.state = state(3);
  showItems();
  const row = await screen.findByRole("region", { name: "Dungeons" });
  const keys = within(row).getByRole("img", {
    name: "Forest Temple Small Keys",
  });
  expect(within(keys).getByText("3")).toBeTruthy();
  const boss = within(row).getByRole("img", {
    name: "Forest Temple Boss Key (missing)",
  });
  expect(veils(boss)).toBe(1);
  expect(within(row).getByRole("img", { name: "Deku Tree Map" })).toBeTruthy();
  // Each row starts with its dungeon's short name, the full one on hover.
  const grid = row.querySelector(".grid");
  expect(grid?.children).toHaveLength(6);
  expect(grid?.children[0]?.textContent).toBe("DT");
  fireEvent.focus(within(row).getByText("FoT"));
  expect((await screen.findByRole("tooltip")).textContent).toBe(
    "Forest Temple",
  );
  // A dungeon without the item still draws it, fainter than missing.
  const absent = within(row).getByRole("img", {
    name: "Deku Tree Small Keys (not in this dungeon)",
  });
  expect(veils(absent)).toBe(2);
  expect(absent.className).not.toMatch(/opacity-\d/);
  expect(row.querySelectorAll("img")).toHaveLength(4);
  // Rows line up with dungeons at one width, so it has no stepper.
  expect(
    within(row).getByRole("button", { name: "Hide Dungeons" }),
  ).toBeTruthy();
  expect(
    within(row).queryByRole("button", { name: "Wider Dungeons" }),
  ).toBeNull();

  backend.send(state(2));
  expect(
    within(
      within(row).getByRole("img", { name: "Forest Temple Small Keys" }),
    ).getByText("2"),
  ).toBeTruthy();
  backend.send(state(0));
  expect(
    within(row).getByRole("img", {
      name: "Forest Temple Small Keys (missing)",
    }),
  ).toBeTruthy();
});

/** A tile's own icon, the stand-in drawn without the dump's. */
const standIn = (tile: HTMLElement) => tile.querySelector("svg.lucide");

test("an icon that doesn't load falls back to zootr-nx's own", async () => {
  showItems();
  const bombs = await screen.findByRole("img", { name: "Bombs" });
  await waitFor(() => expect(bombs.querySelector("img")).toBeTruthy());
  act(() => bombs.querySelector("img")?.dispatchEvent(new Event("error")));
  expect(bombs.querySelector("img")).toBeNull();
  expect(standIn(bombs)).toBeTruthy();

  // A rebuild tries the dump's icon again.
  act(() => useItems.setState({ art: "building" }));
  act(() => useItems.setState({ art: "game" }));
  expect(bombs.querySelector("img")).toBeTruthy();
});

test("with game assets off, tiles draw zootr-nx's icons and build nothing", async () => {
  const icons = vi.fn(() => backend.icons);
  backend.state = { ...backend.state, game_art: false };
  backend.build = icons;
  showItems();
  const bombs = await screen.findByRole("img", { name: "Bombs" });
  expect(standIn(bombs)).toBeTruthy();
  expect(bombs.querySelector("img")).toBeNull();
  expect(screen.queryByText(/Building icons/)).toBeNull();
  expect(icons).not.toHaveBeenCalled();

  // Turned on, every window builds the dump's icons and draws them.
  backend.send({ ...backend.state, game_art: true });
  await waitFor(() => expect(bombs.querySelector("img")).toBeTruthy());
  expect(icons).toHaveBeenCalledOnce();
  expect(useItems.getState().art).toBe("game");

  // Turned off again, back to zootr-nx's.
  backend.send({ ...backend.state, game_art: false });
  expect(standIn(bombs)).toBeTruthy();
});

test("a failed icon build falls back to zootr-nx's icons and says why", async () => {
  backend.icons = Promise.resolve({ status: "error", error: "No icons" });
  showItems();
  const bombs = await screen.findByRole("img", { name: "Bombs" });
  expect(await screen.findByText("No icons")).toBeTruthy();
  expect(useItems.getState().art).toBe("fallback");
  expect(standIn(bombs)).toBeTruthy();
});

test("the pop out renders the same grid and follows events", async () => {
  render(<TrackerWindow />);
  expect(
    await screen.findByRole("img", { name: "Hammer (missing)" }),
  ).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Songs" })).toBeNull();
  expect(screen.queryByRole("toolbar")).toBeNull();
  expect(document.body.style.background).toContain("0, 255, 0");

  const hammer = cell("Hammer");
  backend.send({ ...backend.state, cells: [hammer] });
  expect(screen.getByRole("img", { name: "Hammer" })).toBeTruthy();
});

test("tiles wait on the icon build, with a status line", async () => {
  let built = (_: unknown) => {};
  backend.icons = new Promise((done) => {
    built = done;
  });
  showItems();
  const bombs = await screen.findByRole("img", { name: "Bombs" });
  expect(screen.getByText(/Building icons/)).toBeTruthy();
  expect(bombs.querySelector("img")).toBeNull();

  await act(async () => built({ status: "ok", data: null }));
  expect(screen.queryByText(/Building icons/)).toBeNull();
  expect(bombs.querySelector("img")).toBeTruthy();
});

test("a banner says the icons are zootr-nx's own until dismissed for good", async () => {
  backend.state = { ...backend.state, game_art: false };
  useUi.setPath("items.bannerDismissed", false);
  showItems();
  const banner = await screen.findByText(/Showing zootr-nx's own icons/);
  fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
  expect(useRoute.getState().tab).toBe("Settings");
  expect(useRoute.getState().section).toBe("settings");

  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(useUi.getState().items.bannerDismissed).toBe(true);
  expect(banner.isConnected).toBe(false);
});

test("the banner stays away while the game's icons draw", async () => {
  useUi.setPath("items.bannerDismissed", false);
  showItems();
  await waitFor(() => expect(useItems.getState().art).toBe("game"));
  expect(screen.queryByText(/Showing zootr-nx's own icons/)).toBeNull();
});

const region = (name: string) => screen.getByRole("region", { name });
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

test("a section moved to another column draws there", async () => {
  showItems();
  await screen.findByRole("region", { name: "Upgrades" });
  expect(region("Upgrades").parentElement).toBe(
    region("Inventory").parentElement,
  );
  press("Move Upgrades right");
  expect(region("Upgrades").parentElement).not.toBe(
    region("Inventory").parentElement,
  );
});

test("width sets icons per row, up to the section's items", async () => {
  showItems();
  await screen.findByRole("region", { name: "Inventory" });
  const grid = () => region("Inventory").querySelector(".grid") as HTMLElement;
  expect(grid().style.gridTemplateColumns).toContain("repeat(2,");
  expect(
    (
      screen.getByRole("button", {
        name: "Wider Inventory",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
  press("Narrower Inventory");
  expect(grid().style.gridTemplateColumns).toContain("repeat(1,");
});

test("up and down reorder a column, hide and show round trip", async () => {
  showItems();
  await screen.findByRole("region", { name: "Upgrades" });
  const order = () =>
    screen.getAllByRole("region").map((r) => r.getAttribute("aria-label"));
  expect(order()).toEqual(["Inventory", "Upgrades"]);
  press("Move Upgrades up");
  expect(order()).toEqual(["Upgrades", "Inventory"]);
  press("Hide Inventory");
  expect(order()).toEqual(["Upgrades"]);
  press("Show Inventory");
  expect(order()).toEqual(["Upgrades", "Inventory"]);
});

test("an option changed just before leaving the tab is still saved", async () => {
  showItems();
  await screen.findByRole("button", { name: "Magenta" });
  press("Magenta");
  cleanup();
  await waitFor(() =>
    expect(itemsOptions).toHaveBeenCalledWith(
      expect.objectContaining({ background: "#ff00ff" }),
    ),
  );
});

test("the background is the shared picker, not a plain color input", async () => {
  showItems();
  expect(document.querySelector('input[type="color"]')).toBeNull();
  // Both of the sidebar's colors open the same component.
  await screen.findByRole("button", { name: "Background color" });
  await screen.findByRole("button", { name: "Missing items color" });
});

test("the key presets set the background, and the picker shows it", async () => {
  showItems();
  await screen.findByRole("button", { name: "Magenta" });
  const swatch = () =>
    screen
      .getByRole("button", { name: "Background color" })
      .querySelector("span")?.style.backgroundColor;
  press("Magenta");
  expect(useItems.getState().options.background).toBe("#ff00ff");
  expect(swatch()).toBe("rgb(255, 0, 255)");
  press("Green");
  expect(useItems.getState().options.background).toBe("#00ff00");
  expect(swatch()).toBe("rgb(0, 255, 0)");
});

test("toasts why the tracker couldn't pop out", async () => {
  backend.popOutFail = "No window";
  showItems();
  fireEvent.click(await screen.findByRole("button", { name: "Pop Out" }));
  await toasted("No window");
});

test("each pop out says what it opens: the grid, or one section", async () => {
  showItems();
  await screen.findByRole("region", { name: "Upgrades" });
  press("Pop Out");
  press("Pop out Upgrades");
  await waitFor(() =>
    expect(itemsPopOut.mock.calls.map(([s]) => s)).toEqual([null, "Upgrades"]),
  );
});
