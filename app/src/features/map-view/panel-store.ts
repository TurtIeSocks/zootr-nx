import { createContext, use } from "react";
import { createStore, type StoreApi, useStore } from "zustand";
import type {
  DoorRow,
  Drawn,
  Here,
  HintSource,
  Looking,
  MapState,
  Row,
} from "@/bindings";
import { type DevView, OFF } from "@/features/map-view/dev-view";
import type { Lit } from "@/features/map-view/lit";
import { hintKey } from "@/lib/checks/hints";
import type { Mode } from "@/lib/map/follow";
import { type Level, WORLD } from "@/lib/map/levels";

/** How long a hover waits before showing a card, and a card waits after
 * the pointer leaves, in ms: sweeping across pins doesn't flash them, and
 * the pointer can cross the gap onto the card. */
const SHOW = 100;
const HIDE = 200;

/** Which filter in the view state a map follows: the Checks tab's, or the
 * pop out's own. */
export type FilterPath = "checks.filter" | "map.filter";

/** The known filter that goes with each. */
export const KNOWN_PATHS = {
  "checks.filter": "checks.known",
  "map.filter": "map.known",
} as const satisfies Record<FilterPath, string>;

/** The way the running game draws each dungeon floor it draws several
 * ways, by dungeon picture name, then floor label. */
export type Following = Partial<Record<string, Partial<Record<string, Drawn>>>>;

/** One map's own state, kept apart from every other map's. Each part of
 * the map reads only what it draws, so a change re-renders only the parts
 * that show it. */
export interface PanelState {
  /** The minimap: following Link at his age, with no controls. */
  bare: boolean;
  /** Lists the checks the map shows beside it. */
  list: boolean;
  /** Offers to pop the map out. */
  popOut: boolean;
  /** Follow's mode to start in. */
  mode: Mode;
  /** The Dev map's: draws the bench seed at the slider's step, every check
   * and what each holds, whatever the filter says. */
  bench: boolean;
  /** What's drawn has been worked out once: until then, nothing draws, so
   * nothing starts from a level or rows it's about to lose. */
  synced: boolean;
  /** Which checks get pins, with its known filter ({@link KNOWN_PATHS}). */
  filter: FilterPath;
  /** The map drawn: the seed's, or in dev mode every pinnable check's. */
  state: MapState;
  /** Every row the map knows, for the cards. */
  all: Row[];
  /** The rows the layers, the age and the search keep, for the badges. */
  layered: Row[];
  /** The rows the filter keeps too: only theirs get pins. */
  rows: Row[];
  doors: DoorRow[];
  /** The level shown. */
  level: Level;
  /** Areas, by name, the reveal setting leaves out. */
  hidden: Set<string>;
  /** The reveal setting is on with no game to ask. */
  lost: boolean;
  /** Dev mode, as the pins and cards read it. */
  dev: DevView;
  /** Why dev mode couldn't draw what it meant to. */
  error?: string;
  /** Where Link is: null with no game, undefined until first asked. */
  here: Here | null | undefined;
  /** Where he is and how the game's camera looks at him, read quicker, while
   * the 3D map turns with it. Null while neither. */
  looking: Looking | null;
  /** The game's {@link Following}: null with no game, undefined until
   * first asked. */
  following: Following | null | undefined;
  /** The Water Temple is done in the running game: undefined with none. */
  after: boolean | undefined;
  /** Link's age as the game last said, or undefined until it has. */
  age: 0 | 1 | undefined;
  /** The mark under the pointer, by hash, once the hover has waited. */
  hover: string | null;
  /** The mark picked in a map that keeps its pick apart from the Checks
   * tab's, by hash: the plando map's. */
  own: string | null;
  /** What the row of the card under the pointer names. */
  lit: Lit | null;
  /** The checks dev mode's Selection card changes at once, by hash. */
  selected: Set<string>;
}

/** What the map's marks call to hover. Each keeps its identity, so a mark
 * handed one doesn't re-render. */
interface PanelActions {
  /** The pointer or focus came onto `hash`'s mark. */
  enter: (hash: string) => void;
  /** It left a mark or the hovered card. */
  leave: () => void;
  /** It came onto the hovered card, which stays. */
  stay: () => void;
  /** The hovered card goes at once. */
  unhover: () => void;
  /** A check's pin or list entry hovered, or left. */
  hoverRow: (row: Row | null) => void;
  /** A hint hovered, or left. */
  hoverHint: (hint: HintSource | null) => void;
  /** Selects `hashes`, added to the selection, or in its place. */
  select: (hashes: string[], add: boolean) => void;
  /** Selects `hash`, or unselects it if it was. */
  toggle: (hash: string) => void;
  /** Selects nothing. */
  unselect: () => void;
}

export type Panel = PanelState & PanelActions;

/** A map with nothing drawn yet. */
const EMPTY: MapState = {
  id: null,
  areas: [],
  floors: {},
  doors: [],
  links: [],
  pins: [],
  hints: [],
  dogs: [],
  refilled: false,
  thaws: {},
};

/** A map's store, from `init` over a map with nothing drawn. */
export function createPanel(init: Partial<PanelState> = {}) {
  let timer: number | undefined;
  return createStore<Panel>()((set, get) => {
    const later = (ms: number, then: () => void) => {
      window.clearTimeout(timer);
      timer = window.setTimeout(then, ms);
    };
    // While a warp runs, the hovered card stays whatever the pointer does.
    const held = () => get().hover !== null && !!get().dev.warping?.busy;
    const enter = (hash: string) => {
      if (!held()) later(SHOW, () => set({ hover: hash }));
    };
    const leave = () => {
      if (!held()) later(HIDE, () => set({ hover: null }));
    };
    return {
      bare: false,
      list: false,
      popOut: false,
      mode: "off",
      bench: false,
      synced: false,
      filter: "map.filter",
      state: EMPTY,
      all: [],
      layered: [],
      rows: [],
      doors: [],
      level: WORLD,
      hidden: new Set(),
      lost: false,
      dev: OFF,
      here: undefined,
      looking: null,
      following: undefined,
      after: undefined,
      age: undefined,
      hover: null,
      own: null,
      lit: null,
      selected: new Set(),
      ...init,
      enter,
      leave,
      stay: () => window.clearTimeout(timer),
      unhover: () => {
        window.clearTimeout(timer);
        set({ hover: null });
      },
      hoverRow: (r) => (r ? enter(r.spot.hash) : leave()),
      hoverHint: (s) => (s ? enter(hintKey(s.name)) : leave()),
      select: (hashes, add) =>
        set((s) => ({
          selected: new Set([...(add ? s.selected : []), ...hashes]),
        })),
      toggle: (hash) =>
        set((s) => {
          const selected = new Set(s.selected);
          if (!selected.delete(hash)) selected.add(hash);
          return { selected };
        }),
      unselect: () => set({ selected: new Set() }),
    };
  });
}

/** The store of the map around the caller. */
export const PanelContext = createContext<StoreApi<Panel> | null>(null);

/** Outside any map (a card in the minimap's drawer, a test): nothing
 * drawn, dev mode off. */
const NONE = createPanel();

/** The store of the map around the caller, for its actions and
 * `getState`. Reading it doesn't subscribe. */
export const usePanelStore = () => use(PanelContext) ?? NONE;

/** What `select` picks from the map around the caller, re-rendering only
 * when that changes. Pick the narrowest value the caller draws. */
export const usePanel = <T>(select: (s: Panel) => T): T =>
  useStore(usePanelStore(), select);
