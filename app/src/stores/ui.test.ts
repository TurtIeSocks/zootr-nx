import { afterEach, expect, test, vi } from "vitest";
import { ROUTE } from "@/stores/route";
import {
  backend,
  batched,
  COLUMNS,
  createUi,
  init,
  LINK_RED,
  memory,
  useUi,
} from "@/stores/ui";

const backendFile = vi.hoisted(() => ({
  uiLoad: vi.fn(),
  uiSave: vi.fn(),
  shared: undefined as ((e: { payload: unknown }) => void) | undefined,
  label: "main",
  onClose: undefined as (() => Promise<void>) | undefined,
}));

vi.mock("@/bindings", () => ({
  commands: { uiLoad: backendFile.uiLoad, uiSave: backendFile.uiSave },
  events: {
    uiShared: {
      listen: async (f: (e: { payload: unknown }) => void) => {
        backendFile.shared = f;
        return () => {};
      },
    },
  },
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: backendFile.label,
    onCloseRequested: async (f: () => Promise<void>) => {
      backendFile.onClose = f;
      return () => {};
    },
  }),
}));

afterEach(() => {
  localStorage.clear();
  vi.clearAllMocks();
});

test("setPath writes through persist, and a store built from the saved JSON has it back", async () => {
  const storage = memory();
  const first = createUi(storage);
  first.setPath("live.columns.name", 200);
  first.setPath("route.tab", "Live");
  expect(storage.saved.get("ui")?.state.live.columns.name).toBe(200);

  const second = createUi(storage);
  await second.persist.rehydrate();
  expect(second.getPath("live.columns.name")).toBe(200);
  expect(second.getPath("route.tab")).toBe("Live");
});

test("a saved shape from an older version is upgraded", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: { page: "Checks" } as never,
    version: 0,
  });
  const ui = createUi(storage, [
    ({ page, ...rest }) => ({ ...rest, route: { ...ROUTE, tab: page } }),
  ]);
  await ui.persist.rehydrate();
  expect(ui.getPath("route.tab")).toBe("Checks");
  expect(ui.getState()).not.toHaveProperty("page");
});

test("a branch saved before a field existed gets that field's default", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: { live: { columns: { time: 60 } } } as never,
    version: 0,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  expect(ui.getPath("live.columns")).toEqual({ ...COLUMNS, time: 60 });
  expect(ui.getPath("route.section")).toBe("settings");
});

test("the saved page becomes a route outside every run", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: { tab: "Settings", section: "Shuffles" } as never,
    version: 2,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  expect(ui.getState().route).toEqual({
    tab: "Settings",
    section: "Shuffles",
    run: null,
    boot: null,
  });
  expect(ui.getState()).not.toHaveProperty("tab");
  expect(ui.getState()).not.toHaveProperty("section");
});

test("Warp's old side goes, and every warp starts at auto", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: {
      dev: { teleport: { tab: "actors", side: "back" } },
    } as never,
    version: 1,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  expect(ui.getPath("dev.teleport")).toEqual({ places: "" });
  expect(ui.getState().warpSpot).toBe("auto");
});

test("Give becomes Items, and Actors keeps All in Map's search and order", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: {
      dev: {
        tab: "give",
        teleport: { tab: "actors", places: "gate", actors: "rock" },
        give: { item: "Item_A", count: 3 },
        actors: { tab: "nearby" },
        sort: { warp: "az", all: "near", nearby: "near" },
        recent: {
          places: ["X/Y"],
          gives: [{ item: "Item_A", count: 1 }],
          values: [],
        },
        stars: { actors: ["1"], items: ["Item_A"], values: [], quests: [] },
      },
    } as never,
    version: 5,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  const dev = ui.getState().dev;
  expect(dev.tab).toBe("items");
  expect(dev.teleport).toEqual({ places: "gate" });
  expect(dev.actors).toEqual({
    query: "rock",
    sort: "distance",
    show: "loaded",
    follow: false,
  });
  expect(dev.recent).toEqual({ places: ["X/Y"], values: [] });
  expect(dev.stars).toEqual({ actors: ["1"], values: [], quests: [] });
  expect(dev).not.toHaveProperty("give");
  expect(dev).not.toHaveProperty("sort");
});

test("the old localStorage keys are taken only when nothing is saved", async () => {
  localStorage.setItem("theme", "dark");
  localStorage.setItem("live-columns", JSON.stringify({ name: 300 }));
  const fresh = createUi(memory());
  await fresh.persist.rehydrate();
  expect(fresh.getPath("theme")).toBe("dark");
  expect(fresh.getPath("live.columns.name")).toBe(300);

  const storage = memory();
  createUi(storage).setPath("theme", "light");
  const saved = createUi(storage);
  await saved.persist.rehydrate();
  expect(saved.getPath("theme")).toBe("light");
});

test("an unknown old theme is left out", async () => {
  localStorage.setItem("theme", "sepia");
  const ui = createUi(memory());
  await ui.persist.rehydrate();
  expect(ui.getPath("theme")).toBe("system");
});

test("batched writes send the first at once, then the last of a beat", async () => {
  const storage = memory();
  const setItem = vi.spyOn(storage, "setItem");
  const file = batched(storage);
  const ui = createUi(file);
  ui.setPath("route.tab", "Items");
  await Promise.resolve();
  expect(setItem).toHaveBeenCalledOnce();
  ui.setPath("route.tab", "Live");
  ui.setPath("route.tab", "Play");
  await Promise.resolve();
  expect(setItem).toHaveBeenCalledOnce();
  await file.flush();
  expect(setItem).toHaveBeenCalledTimes(2);
  expect(storage.saved.get("ui")?.state.route.tab).toBe("Play");
});

test("a flush waits for a write already on its way", async () => {
  const storage = memory();
  let land = () => {};
  vi.spyOn(storage, "setItem").mockImplementationOnce(
    () => new Promise<void>((done) => (land = done)),
  );
  const file = batched(storage);
  createUi(file).setPath("route.tab", "Items");
  let flushed = false;
  const flush = file.flush().then(() => (flushed = true));
  await Promise.resolve();
  expect(flushed).toBe(false);
  land();
  await flush;
  expect(flushed).toBe(true);
});

test("a write waits for the one before it", async () => {
  const storage = memory();
  let land = () => {};
  const setItem = vi
    .spyOn(storage, "setItem")
    .mockImplementationOnce(() => new Promise<void>((done) => (land = done)));
  const file = batched(storage);
  const ui = createUi(file);
  ui.setPath("route.tab", "Items");
  ui.setPath("route.tab", "Live");
  const flush = file.flush();
  await Promise.resolve();
  expect(setItem).toHaveBeenCalledOnce();
  land();
  await flush;
  expect(setItem).toHaveBeenCalledTimes(2);
  expect(storage.saved.get("ui")?.state.route.tab).toBe("Live");
});

test("a steady stream of changes still saves every beat", async () => {
  vi.useFakeTimers();
  try {
    const storage = memory();
    const setItem = vi.spyOn(storage, "setItem");
    const ui = createUi(batched(storage));
    for (let i = 0; i < 10; i++) {
      ui.setPath("route.tab", i % 2 ? "Live" : "Items");
      await vi.advanceTimersByTimeAsync(100);
    }
    // A debounce would have written nothing while changes kept coming.
    expect(setItem.mock.calls.length).toBeGreaterThanOrEqual(3);
  } finally {
    vi.useRealTimers();
  }
});

test("the backend keeps the theme in the shared part and lays it over the window's", async () => {
  backendFile.uiSave.mockResolvedValue({ status: "ok", data: null });
  await backend.setItem("ui", {
    state: { ...useUi.getInitialState(), theme: "dark" },
    version: 0,
  });
  const [own, shared] = backendFile.uiSave.mock.calls[0] ?? [];
  expect(shared).toEqual({
    theme: "dark",
    linkArrow: LINK_RED,
    mapReveal: "all",
    mapAuto: true,
    mapFound: true,
    mapBackground: null,
    mapFill: false,
    mapPinSize: 1,
    mapHintSize: 1,
    mapRoomSize: 1,
    mapZoneFill: 0.3,
    mapPaint: useUi.getState().mapPaint,
    mapHiddenKinds: [],
    mapDreamWorld: true,
    mapDev: false,
    mapClearBoth: false,
    mapBothAges: false,
    measureTicks: ["level-jump", "hover", "boomerang", "hookshot", "longshot"],
    warpSpot: "auto",
  });
  expect(own.state).not.toHaveProperty("theme");
  expect(own.state.route.tab).toBe("Play");
  // Dev mode is one switch for every map window.
  expect(own.state).not.toHaveProperty("mapDev");

  backendFile.uiLoad.mockResolvedValue({
    status: "ok",
    data: { own: null, shared: { theme: "light" } },
  });
  expect(await backend.getItem("ui")).toEqual({
    state: { theme: "light" },
    version: 8,
  });
});

test("a pop out sends only the shared keys any window sets", async () => {
  backendFile.uiSave.mockResolvedValue({ status: "ok", data: null });
  backendFile.label = "dev";
  try {
    await backend.setItem("ui", {
      state: {
        ...useUi.getInitialState(),
        theme: "dark",
        warpSpot: "top",
        mapPinSize: 1.5,
      },
      version: 0,
    });
  } finally {
    backendFile.label = "main";
  }
  const [own, shared] = backendFile.uiSave.mock.calls.at(-1) ?? [];
  expect(shared).toEqual({
    warpSpot: "top",
    mapFill: false,
    mapPinSize: 1.5,
    mapHintSize: 1,
    mapRoomSize: 1,
    mapZoneFill: 0.3,
    mapPaint: useUi.getState().mapPaint,
    mapHiddenKinds: [],
    mapDreamWorld: true,
    mapDev: false,
    mapClearBoth: false,
    mapBothAges: false,
    measureTicks: ["level-jump", "hover", "boomerang", "hookshot", "longshot"],
  });
  expect(own.state).not.toHaveProperty("warpSpot");
  expect(own.state).not.toHaveProperty("theme");
});

test("init drops the old keys, saves what it took, and follows the shared part", async () => {
  useUi.persist.clearStorage();
  localStorage.setItem("theme", "dark");
  await init();
  expect(localStorage.getItem("theme")).toBeNull();
  expect(useUi.getState().theme).toBe("dark");
  expect(useUi.persist.getOptions().storage?.getItem("ui")).toMatchObject({
    state: { theme: "dark" },
  });
  expect(backendFile.onClose).toBeDefined();

  backendFile.shared?.({ payload: { theme: "light" } });
  expect(useUi.getState().theme).toBe("light");
});

test("the checks' old Spoilers switch goes", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: { checks: { query: "a", filter: "all", spoilers: true } } as never,
    version: 4,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  expect(ui.getState().checks).toEqual({
    query: "a",
    filter: "all",
    known: "all",
    sort: "area",
    folds: {},
  });
});

test("the old Rooms layer's switch goes, and Derived pieces starts off", async () => {
  const storage = memory();
  storage.setItem("ui", { state: { mapRooms: true } as never, version: 6 });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  expect(ui.getState()).not.toHaveProperty("mapRooms");
  expect(ui.getState().mapDerived).toBe(false);
});

test("debug's own Rooms box is the one kept", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: { mapGameRooms: true, mapDevGameRooms: false } as never,
    version: 7,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  expect(ui.getState()).not.toHaveProperty("mapDevGameRooms");
  expect(ui.getState().mapGameRooms).toBe(false);
});
