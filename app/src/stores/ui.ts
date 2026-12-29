import { getCurrentWindow } from "@tauri-apps/api/window";
import { create } from "zustand";
import {
  type PersistStorage,
  persist,
  type StorageValue,
} from "zustand/middleware";
import { dotPath } from "zustand-dot";
import {
  type CheckKind,
  commands,
  type DockSide,
  events,
  type Level,
  type OnGame,
  type PopMode,
  type Show,
  type Value,
  type WarpSpot,
} from "@/bindings";
import { call, message } from "@/lib/api";
import type { Folds } from "@/lib/checks/folds";
import type { Sort } from "@/lib/checks/nearby";
import type { Filter, KnownFilter } from "@/lib/checks/rows";
import { KIND_ORDER } from "@/lib/map/check-kinds";
import type { Follow } from "@/lib/map/follow";
import { type Level as MapLevel, WORLD } from "@/lib/map/levels";
import type { Reveal } from "@/lib/map/reveal";
import { SAVE_UI, type SaveUi } from "@/lib/save/state";
import type { LastPicks } from "@/lib/section";
import type { SpoilerTab } from "@/lib/spoiler/rows";
import { THEMES, type Theme } from "@/lib/theme";
import type { PaintPicks } from "@/stores/moments-pages";
import { mirrorRoute, ROUTE, type Route, upgradeRoute } from "@/stores/route";
import { dropGone } from "@/stores/ui-gone";
import type { TabOf, TREE } from "@/tree";

/** Live's resizable columns, in pixels. Change takes whatever is left. */
export const COLUMNS = { time: 48, name: 360, type: 112 };
/** Live's column widths, by column. */
export type Widths = typeof COLUMNS;

/** The dev panel's tabs, from the tree. */
export type DevTab = TabOf<typeof TREE.dev>;

/** A search result opened, by its group and its key in that group. */
export interface Found {
  group: string;
  key: string;
}

/** What a settings page's reset puts back: the defaults, or the seed
 * drift measures from. */
export type ResetTo = "defaults" | "seed";

/** The way to share a run the Share button leads with: the one used last. */
export type ShareTo =
  "string" | "seed" | "settings" | "everything" | "mod" | "save" | "spoiler";

/** What the dev panel stars beside places: placement hashes (as text),
 * GameData names and quests. */
export interface DevStars {
  actors: string[];
  values: string[];
  quests: string[];
}

/** The actor list's order: nearest Link first, by name, or by whether
 * each one shows (hidden by us first). */
export type ActorSort = "distance" | "az" | "visibility";

/** Which of the map's placements the actor list shows: every one, those
 * the game has loaded, or those the panel hid. */
export type ActorShow = "all" | "loaded" | "hidden";

/** Link's arrow on the pause map: its red. */
export const LINK_RED = "#c62828";

/** How a pop out looks, in every mode: a streamer's capture keys on it. */
export interface Look {
  /** "theme", "transparent", or a CSS color. */
  background: string;
  /** From 0.2 to 1. */
  opacity: number;
  /** Its content's zoom, from 0.5 to 2. */
  scale: number;
  /** A map's controls: always shown, or faded until the cursor is over it. */
  controls: "shown" | "fade";
}

export interface Ui {
  /** The page open and the run it is in. */
  route: Route;
  /** Shared: every window shows the main window's. */
  theme: Theme;
  /** Where this window last sat, in physical pixels, or null for wherever
   * the OS puts it. Each window's part of `ui.json` is its own, so every
   * pop out keeps its own spot. */
  windowAt: { x: number; y: number } | null;
  /** How big this window last was open, in physical pixels, or null for its
   * own size. A window sized to what it draws (the items, a section) sets
   * it only when made bigger than that. */
  windowSize: { width: number; height: number } | null;
  /** A pop out's mode, the side of the game it docks to, whether it's
   * collapsed to its bar, and as an overlay: its spot on the game, when it
   * shows, whether only in play, and whether it takes clicks (null for its own default, see
   * `features/window-frame/overlay.ts`). Its look is every mode's. */
  pop: {
    mode: PopMode;
    side: DockSide;
    collapsed: boolean;
    on: OnGame | null;
    show: Show | null;
    inPlay: boolean | null;
    clicks: boolean | null;
    look: Look;
  };
  /** The Live tab's columns, view and filter. */
  live: {
    columns: Widths;
    /** Quiet hides unnamed values. */
    quiet: boolean;
    /** The filter typed over the log. */
    grep: string;
    /** Back to back changes of one value show as one row. */
    fold: boolean;
    /** Kinds of value the log leaves out. A kind not listed shows. */
    hiddenKinds: string[];
    /** Where you had reached: the session's log and the next row's id.
     * Rows after it flash. */
    seen: { log: string | null; id: number };
  };
  /** The Logs page's filter, and the levels it leaves out. */
  logs: { grep: string; hidden: Level[] };
  /** The Checks tab's search, filter and sort, and which of its sections
   * are folded (see {@link Folds}). */
  checks: {
    query: string;
    filter: Filter;
    known: KnownFilter;
    sort: Sort;
    folds: Folds;
  };
  /** The map pop out's own filters (the Map tab shares the Checks tab's),
   * the list's search, and Follow and the level shown as last left, or
   * null for the window's own start. */
  map: {
    filter: Filter;
    known: KnownFilter;
    query: string;
    follow: Follow | null;
  };
  /** The colour of Link's arrow on the map, in every window. */
  linkArrow: string;
  /** How much of the map shows, as the game's pause map would. */
  mapReveal: Reveal;
  /** The map shows Link's age in the running game, not one picked. */
  mapAuto: boolean;
  /** A done pin shows what Link found there. */
  mapFound: boolean;
  /** The color the maps draw on, or null for the theme's own surface. */
  mapBackground: string | null;
  /** Shared: each map opens zoomed to fill the view with what it paints. The
   * minimap always does. */
  mapFill: boolean;
  /** Shared: how big the map's check pins are, against the radius the map
   * picks for its own view. 1 is that radius. */
  mapPinSize: number;
  /** Shared: how big the hints' marks are, as `mapPinSize` is for
   * the check pins. */
  mapHintSize: number;
  /** Shared: how big dev mode's key doors and landmarks are, as
   * `mapPinSize` is for the check pins. */
  mapRoomSize: number;
  /** Shared: which check kinds get no pin, and no row in the list beside
   * the map. */
  mapHiddenKinds: CheckKind[];
  /** Shared: the Dream World's checks get pins, and rows in the list beside
   * the map. */
  mapDreamWorld: boolean;
  /** Shared: pins for the Gold Skulltulas the seed leaves unshuffled,
   * whatever `mapHiddenKinds` hides. */
  mapSkulltulas: boolean;
  /** Shared: the same for the heart pieces. */
  mapHeartPieces: boolean;
  /** The spot by a thing every warp to one lands at: the map's Warp
   * here's and the dev panel's actors'. Any window sets it. */
  warpSpot: WarpSpot;
  /** The map's dev mode: every check, whatever the seed, filter or reveal
   * setting. Each map window keeps its own. */
  mapDev: boolean;
  /** Clearing a map in dev mode clears the other age's too. Shared, so
   * it's picked once for every map. */
  mapClearBoth: boolean;
  /** A zone drawn in dev mode is of both ages, as the last zone set by its
   * card. Shared, so it's picked once for every map. */
  mapBothAges: boolean;
  /** Dev mode's Zones layer: each zone outlined by hand, with its name. */
  mapZones: boolean;
  /** Shared: how solid a zone's tint is, 0 to 1. */
  mapZoneFill: number;
  /** Shared: what's picked on the 3D map's paint card, for every tool. */
  mapPaint: PaintPicks;
  /** Dev mode's Links layer: the links of yours between the logic's parts,
   * drawn or reviewed. */
  mapLinks: boolean;
  /** Dev mode's Derived pieces layer: the logic's parts with no outline of their
   * own, faint under the map, and the links nobody has reviewed. */
  mapDerived: boolean;
  /** Dev mode's Doors layer: each door between two of a dungeon's rooms, by
   * what holds it shut, with the keys the key calculator asks behind a
   * small-key one. */
  mapDoors: boolean;
  /** Dev mode's Landmarks layer: what on the map asks a skill of Link,
   * with the links through each. */
  mapLandmarks: boolean;
  /** Debug's Not mapped layer: a warning sign on each puzzle no rule names
   * and each zone no link leads into. */
  mapSigns: boolean;
  /** Debug's Rooms layer: each dungeon floor's rooms as the game's map
   * draws them, tinted, outlined and named. A click opens one's card. */
  mapGameRooms: boolean;
  /** Debug's Floor types layer: each room's floor cut by surface
   * (ground, water, poison, lava), on dungeons and areas alike. */
  mapFloorZones: boolean;
  /** Debug's Objects layer: what Link interacts with and every enemy
   * spawn, by kind, on dungeons and areas alike. */
  mapObjects: boolean;
  /** Debug's Hookshot reach layer: each hookshot target with the floor
   * Link can fire the Hookshot or the Longshot at it from. */
  mapHooks: boolean;
  /** Debug's map shows an area in 3D. */
  mapThree: boolean;
  /** What colors the 3D map's ground: the map's art, how high it is or how
   * steep. */
  mapGroundLook: "art" | "height" | "slope";
  /** The 3D map draws a line at each m of height. */
  mapGroundLines: boolean;
  /** It tints water by whether Link wades or swims there. */
  mapGroundWater: boolean;
  /** It draws the walls Link bumps into and can't see. */
  mapGroundUnseen: boolean;
  /** It draws the hills past where the map's art ends. */
  mapGroundHills: boolean;
  /** It draws a dungeon's walls in the game's own pictures. */
  mapGroundSkins: boolean;
  /** While the 3D map follows Link, what it takes from the game's camera:
   * nothing, the way it faces, or its tilt too. */
  mapTurns: "off" | "turn" | "tilt";
  /** The abilities marked along a measurement on the map, by id. */
  measureTicks: string[];
  /** The spoiler's tab, its Way of the Hero filter, and its checks
   * search. */
  spoiler: { tab: SpoilerTab; heroOnly: boolean; query: string };
  /** Each Archipelago seed's server and password, by history id. */
  ap: { rooms: Record<number, { server: string; password: string }> };
  /** The Timeline lists the areas Link loaded between its checks. */
  timeline: { areas: boolean };
  /** The Plando page shows its pins as a table or on the map, the map's
   * level, and whether its Items drawer is open. */
  plando: { view: PlandoView; level: MapLevel; drawer: boolean };
  /** The Items tab's banner about zootr-nx's own icons was dismissed. */
  items: { bannerDismissed: boolean };
  /** The first-launch setup stepper was finished or skipped. */
  welcome: { done: boolean };
  /** The release the update notice was told to skip. */
  update: { skipped: string | null };
  /** The sections closed on the settings pages, by `group/section`, the
   * reset a page's split button leads with (the one used last), and each
   * setting's last pick, which its section's All brings back. */
  settings: { closed: string[]; reset: ResetTo; picks: LastPicks };
  /** The Share button's lead, the way to share a run used last. */
  share: { lead: ShareTo };
  /** The search's last results opened, newest first. */
  find: { recent: Found[] };
  /** The Save page, its pending work kept per run. */
  save: SaveUi;
  /** The Colors preview: Texture or Model, What changes, and each
   * palette's texture sheet and model view, by palette id. */
  colors: {
    tab: "texture" | "model";
    changes: boolean;
    sheets: Record<string, number>;
    views: Record<string, number>;
  };
  /** The dev panel's picks and drafts. */
  dev: {
    /** The open tab. */
    tab: DevTab;
    /** Warp's search. */
    teleport: { places: string };
    /** The GameData name picked in Set. */
    set: { name: string };
    /** The quest and step picked in Quest step. */
    quest: { challenge: string; step: string };
    /** The actor list's search and order, and whether it reads again
     * every few seconds as Link moves. */
    actors: {
      query: string;
      sort: ActorSort;
      show: ActorShow;
      follow: boolean;
    };
    /** The places starred, `MAP/SPOT`, in the order starred. */
    starred: string[];
    /** Everything else starred, in the order starred, kept whether or not
     * it's on screen. */
    stars: DevStars;
    /** What was done lately, newest first, for one-click repeats. */
    recent: {
      /** Places warped to. */
      places: string[];
      /** GameData names set, with the value set. */
      values: { name: string; value: string }[];
    };
  };
}

/** A pop out's shape before it's changed. */
export const POP: Ui["pop"] = {
  mode: "window",
  side: "right",
  collapsed: false,
  on: null,
  show: null,
  inPlay: null,
  clicks: null,
  look: { background: "theme", opacity: 1, scale: 1, controls: "shown" },
};

const INITIAL: Ui = {
  route: ROUTE,
  theme: "system",
  windowAt: null,
  windowSize: null,
  pop: POP,
  live: {
    columns: COLUMNS,
    quiet: true,
    grep: "",
    fold: true,
    hiddenKinds: [],
    seen: { log: null, id: 0 },
  },
  logs: { grep: "", hidden: [] },
  checks: { query: "", filter: "all", known: "all", sort: "area", folds: {} },
  map: { filter: "all", known: "all", query: "", follow: null },
  linkArrow: LINK_RED,
  mapReveal: "all",
  mapAuto: true,
  mapFound: true,
  mapBackground: null,
  mapFill: false,
  mapPinSize: 1,
  mapHintSize: 1,
  mapRoomSize: 1,
  mapHiddenKinds: [],
  mapDreamWorld: true,
  mapSkulltulas: false,
  mapHeartPieces: false,
  warpSpot: "auto",
  mapDev: false,
  mapClearBoth: false,
  mapBothAges: false,
  mapZones: true,
  mapZoneFill: 0.3,
  mapPaint: {
    size: 2,
    step: 0.5,
    shore: true,
    apart: true,
    least: 20,
    wide: 3,
    fill: 20,
    jumps: 100,
    full: true,
  },
  mapLinks: true,
  mapDerived: false,
  mapDoors: true,
  mapLandmarks: false,
  mapSigns: false,
  mapGameRooms: true,
  mapFloorZones: false,
  mapObjects: false,
  mapHooks: false,
  mapThree: false,
  mapGroundLook: "art",
  mapGroundLines: true,
  mapGroundWater: true,
  mapGroundUnseen: false,
  mapGroundHills: false,
  mapGroundSkins: true,
  mapTurns: "off",
  measureTicks: ["level-jump", "hover", "boomerang", "hookshot", "longshot"],
  spoiler: { tab: "spheres", heroOnly: false, query: "" },
  ap: { rooms: {} },
  timeline: { areas: true },
  plando: { view: "table", level: WORLD, drawer: true },
  items: { bannerDismissed: false },
  welcome: { done: false },
  update: { skipped: null },
  settings: { closed: [], reset: "defaults", picks: {} },
  share: { lead: "string" },
  find: { recent: [] },
  save: SAVE_UI,
  colors: { tab: "texture", changes: false, sheets: {}, views: {} },
  dev: {
    tab: "warp",
    teleport: { places: "" },
    set: { name: "" },
    quest: { challenge: "", step: "" },
    actors: { query: "", sort: "distance", show: "loaded", follow: false },
    starred: [],
    stars: { actors: [], values: [], quests: [] },
    recent: { places: [], values: [] },
  },
};

/** How the Plando page shows its pins. */
export type PlandoView = "table" | "map";

/** The main window's label, the one that sets every shared key. */
const MAIN = "main";
/** Whether this is the main window. */
export const isMain = () => getCurrentWindow().label === MAIN;
/** The minimap's window, as `pop_out::MINIMAP` names it. */
export const MINIMAP = "minimap";

/** Keys the main window sets for every window. */
const SHARED = [
  "theme",
  "linkArrow",
  "mapReveal",
  "mapAuto",
  "mapFound",
  "mapBackground",
  "mapFill",
  "mapPinSize",
  "mapHintSize",
  "mapRoomSize",
  "mapZoneFill",
  "mapPaint",
  "mapHiddenKinds",
  "mapDreamWorld",
  "mapDev",
  "mapClearBoth",
  "mapBothAges",
  "warpSpot",
  "measureTicks",
] as const satisfies (keyof Ui)[];

/** The shared keys any window sets, not only the main one: a pick in a
 * pop out leads in every window. The map's own settings are here because
 * the map pop out has its own copy of that popover, and dev mode is one
 * switch for every map. The marks are picked on the dev panel's card too. */
const ANY_WINDOW = [
  "warpSpot",
  "mapFill",
  "mapPinSize",
  "mapHintSize",
  "mapRoomSize",
  "mapZoneFill",
  "mapPaint",
  "mapHiddenKinds",
  "mapDreamWorld",
  "mapDev",
  "mapClearBoth",
  "mapBothAges",
  "measureTicks",
] as const satisfies (typeof SHARED)[number][];

/** Each step upgrades a saved shape one version. A changed shape adds one. */
type Upgrade = (saved: Record<string, unknown>) => Record<string, unknown>;
const UPGRADES: Upgrade[] = [
  // Settings checklists started closed, kept by `open`. Every section now
  // starts open, kept by `closed`.
  (saved) => ({ ...saved, settings: { closed: [] } }),
  // Warp's side was one of four, `front` unpicked. One spot, `auto` first,
  // now serves the map's Warp here too (`warpSpot`), and the old
  // `front` was never a pick against `auto`, so it goes.
  (saved) => {
    const dev = saved.dev;
    if (!isObject(dev) || !isObject(dev.teleport)) return saved;
    const { side: _, ...teleport } = dev.teleport;
    return { ...saved, dev: { ...dev, teleport } };
  },
  upgradeRoute,
  dropGone,
  // The checks' Spoilers switch is gone: each check reveals what it holds
  // on a click.
  (saved) => {
    if (!isObject(saved.checks)) return saved;
    const { spoilers: _, ...checks } = saved.checks;
    return { ...saved, checks };
  },
  upgradeDev,
  // Dev mode's Rooms layer is Derived pieces now, off until it's turned on.
  ({ mapRooms: _, ...saved }) => saved,
  // Rooms (game) had a box for everyone and one for debug: debug's stays.
  ({ mapGameRooms: _, mapDevGameRooms, ...saved }) => ({
    ...saved,
    ...(mapDevGameRooms !== undefined && { mapGameRooms: mapDevGameRooms }),
  }),
];

/** The dev panel's Give tab became Items, a grid with nothing kept, and
 * Warp and Actors each kept one list: Actors' All in Map, whose search
 * and order it takes. Nearby's order goes, and Near is now Distance. */
function upgradeDev(saved: Record<string, unknown>): Record<string, unknown> {
  const dev = saved.dev;
  if (!isObject(dev)) return saved;
  const { give: _g, sort, teleport, actors: _a, recent, stars, ...rest } = dev;
  const all = isObject(sort) ? sort.all : undefined;
  const actors = {
    query: isObject(teleport) ? (teleport.actors ?? "") : "",
    sort: all === "az" ? "az" : "distance",
    follow: false,
  };
  const drop = (v: unknown, key: string) => {
    if (!isObject(v)) return v;
    const { [key]: _, ...kept } = v;
    return kept;
  };
  return {
    ...saved,
    dev: {
      ...rest,
      ...(rest.tab === "give" && { tab: "items" }),
      teleport: { places: isObject(teleport) ? (teleport.places ?? "") : "" },
      actors,
      recent: drop(recent, "gives"),
      stars: drop(stars, "items"),
    },
  };
}

type Saved = StorageValue<Ui>;
/** At most one write this often, so typing saves once a beat. */
const WAIT = 300;

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** `saved` over `defaults`, branch by branch, so a branch saved before a
 * field was added still gets that field's default. */
export function fill<T>(defaults: T, saved: unknown): T {
  if (!isObject(defaults) || !isObject(saved)) return defaults;
  const out: Record<string, unknown> = { ...defaults };
  for (const [key, value] of Object.entries(saved)) {
    const had = out[key];
    out[key] = isObject(had) ? fill(had, value) : value;
  }
  return out as T;
}

/** The two localStorage keys from before `ui.json`. */
const LEGACY = { theme: "theme", columns: "live-columns" };

function legacy(): Record<string, unknown> {
  try {
    const theme = THEMES.find((t) => t === localStorage.getItem(LEGACY.theme));
    const columns = JSON.parse(localStorage.getItem(LEGACY.columns) ?? "null");
    return { ...(theme && { theme }), ...(columns && { live: { columns } }) };
  } catch {
    return {};
  }
}

/** Removes the old keys. True when there were any. */
function dropLegacy(): boolean {
  try {
    const had = Object.values(LEGACY).some((k) => localStorage.getItem(k));
    for (const k of Object.values(LEGACY)) localStorage.removeItem(k);
    return had;
  } catch {
    return false;
  }
}

/** `ui.json` through the backend: this window's part, plus the shared part. */
export const backend: PersistStorage<Ui> = {
  getItem: async () => {
    const { own, shared } = await call(commands.uiLoad());
    if (!own && !shared) return null;
    const saved = (own ?? { state: {}, version: UPGRADES.length }) as Saved;
    return { ...saved, state: { ...saved.state, ...(shared as object) } };
  },
  setItem: async (_, { state, version }) => {
    const own: Record<string, unknown> = { ...state };
    const shared: Record<string, unknown> = {};
    const sets = isMain() ? SHARED : ANY_WINDOW;
    for (const key of SHARED) {
      if ((sets as readonly string[]).includes(key)) shared[key] = state[key];
      delete own[key];
    }
    await call(
      commands.uiSave({ state: own, version } as Value, shared as Value),
    );
  },
  removeItem: () => {},
};

/**
 * `storage` with at most one write every `WAIT` ms. A change after a quiet
 * spell is written at once, and those within the next `WAIT` ms go as one
 * write at its end, the last of them. So a steady stream (Live marking rows
 * seen) still saves every beat, and a quit, which skips `flush`, loses at
 * most one beat's changes.
 */
export function batched(storage: PersistStorage<Ui>) {
  let pending: [string, Saved] | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let writing: Promise<void> = Promise.resolve();
  const write = (item: [string, Saved]) => {
    // Each waits for the one before it, so an older view never lands last.
    writing = writing
      .then(() => storage.setItem(...item))
      .then(
        () => {},
        (e) => console.error(`Couldn't save the view: ${message(e)}`),
      );
    return writing;
  };
  /** Writes what's waiting, and returns once every write has landed. */
  const flush = async () => {
    clearTimeout(timer);
    timer = undefined;
    const item = pending;
    pending = undefined;
    if (item) await write(item);
    await writing;
  };
  const setItem = (name: string, value: Saved) => {
    if (timer) {
      pending = [name, value];
      return;
    }
    timer = setTimeout(flush, WAIT);
    void write([name, value]);
  };
  return { ...storage, setItem, flush };
}

/** A storage held in memory, for tests. */
export function memory(): PersistStorage<Ui> & { saved: Map<string, Saved> } {
  const saved = new Map<string, Saved>();
  return {
    saved,
    getItem: (name) => saved.get(name) ?? null,
    setItem: (name, value) => void saved.set(name, value),
    removeItem: (name) => void saved.delete(name),
  };
}

/** The mode a pop out opens in the first time: the minimap is an overlay,
 * the rest windows. */
function firstMode(): PopMode {
  try {
    return getCurrentWindow().label === MINIMAP ? "overlay" : "window";
  } catch {
    return "window";
  }
}

export function createUi(
  storage: PersistStorage<Ui>,
  upgrades: Upgrade[] = UPGRADES,
) {
  return create<Ui>()(
    persist(
      dotPath(() => ({ ...INITIAL, pop: { ...POP, mode: firstMode() } })),
      {
        name: "ui",
        storage,
        version: upgrades.length,
        // `merge` fills in whatever an upgraded shape still lacks.
        migrate: (saved, version) =>
          upgrades
            .slice(version)
            .reduce(
              (s, up) => up(s),
              saved as Record<string, unknown>,
            ) as unknown as Ui,
        // Nothing saved yet: take what localStorage kept before ui.json.
        merge: (saved, current) => fill(current, saved ?? legacy()),
        skipHydration: true,
      },
    ),
  );
}

const file = batched(backend);
// Tests never reach the backend.
export const useUi = createUi(
  import.meta.env.MODE === "test" ? memory() : file,
);

mirrorRoute(useUi);

/** Returns once this window's view is in `ui.json`: before another
 * window is built from it. */
export const saveUi = (): Promise<void> =>
  import.meta.env.MODE === "test" ? Promise.resolve() : file.flush();

/** Takes the main window's shared part, unless it already has it. */
function takeShared(shared: Value) {
  const state = useUi.getState();
  const next = fill(state, shared);
  if (SHARED.some((k) => next[k] !== state[k])) useUi.setState(next, true);
}

let loading: Promise<void> | undefined;

/** Loads this window's view state, once. Each window's root waits on it. */
export function init(): Promise<void> {
  loading ??= (async () => {
    await useUi.persist.rehydrate();
    // Hydrating doesn't save, so what came from localStorage is saved now.
    if (dropLegacy()) useUi.setState(useUi.getState());
    await events.uiShared.listen((e) => takeShared(e.payload));
    // The last change before closing would otherwise wait out `WAIT`.
    await getCurrentWindow().onCloseRequested(file.flush);
  })();
  return loading;
}

/** `list` with `item` first and any equal one dropped, at most `max`
 * long: a recents list. */
export function remember<T>(
  list: T[],
  item: T,
  max: number,
  same: (a: T, b: T) => boolean = (a, b) => a === b,
): T[] {
  return [item, ...list.filter((x) => !same(x, item))].slice(0, max);
}

/** Opens or closes a settings page's section, by its id. */
export const setSectionOpen = (id: string, open: boolean) =>
  useUi.setPath("settings.closed", (c) =>
    open ? c.filter((t) => t !== id) : [...c, id],
  );

/** Steps the theme on: system, light, dark, round again. */
export const nextTheme = () =>
  useUi.setPath(
    "theme",
    (t) => THEMES[(THEMES.indexOf(t) + 1) % THEMES.length] ?? t,
  );

export const setHiddenKinds = (on: boolean, kind?: CheckKind) => {
  if (kind) {
    useUi.setState((prev) => ({
      mapHiddenKinds: on
        ? prev.mapHiddenKinds.filter((k) => k !== kind)
        : [...prev.mapHiddenKinds, kind],
    }));
  } else {
    useUi.setState({ mapHiddenKinds: on ? [] : KIND_ORDER });
  }

  return useUi.getState().mapHiddenKinds;
};
