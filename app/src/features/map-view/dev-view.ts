import type {
  DevLogic,
  DoorRow,
  MapPart,
  MapShortcut,
  MapState,
  PlandoPins,
  Row,
  Spot,
} from "@/bindings";
import type { RequestController } from "@/lib/request";

/** What the map's pins and cards read of dev mode. */
export interface DevView {
  /** Dev mode is on. */
  on: boolean;
  /** The checks the installed seed didn't deal (every check with no seed),
   * by hash: each has a row of its own making, with no status. */
  undealt: Set<string>;
  /** The checks with a pin, by hash: those a warp can reach. */
  pinned: Set<string>;
  /** Runs a warp, saying over the map why one failed. */
  warping?: RequestController;
  /** The logic its pins and cards show, once read. */
  logic?: DevLogic | null;
  /** Reads the logic files again, after an override writes one. */
  reload?: () => void;
  /** Each part of the map a warp lands in, once read. */
  parts?: MapPart[];
  /** Each warp to a moment of the game, under its area, once read. */
  shortcuts?: MapShortcut[];
}

/** Dev mode off. */
export const OFF: DevView = {
  on: false,
  undealt: new Set(),
  pinned: new Set(),
};

/** A row for a check the seed didn't deal: unchecked, unmarked, with no
 * status. */
export const undealtRow = (spot: Spot): Row => ({
  spot,
  checked: false,
  known: false,
  tracked: false,
  flag: null,
  label: null,
  mark: null,
  status: "unknown",
  age: null,
  first: null,
  by: null,
  ticked: null,
  hint: null,
  got: null,
  unshuffled: false,
});

/** What dev mode draws: every pinnable check's pins, the seed's rows and
 * a row for each check it didn't deal, and each door's dungeon as though
 * seen. */
export function devMap(
  state: MapState,
  rows: Row[],
  doors: DoorRow[],
  every: PlandoPins,
) {
  const dealt = new Set(rows.map((r) => r.spot.hash));
  const more = every.spots.filter((s) => !dealt.has(s.hash)).map(undealtRow);
  return {
    state: { ...state, pins: every.pins },
    rows: [...rows, ...more],
    doors: doors.map((d) => ({ ...d, found: d.found ?? d.behind })),
    undealt: new Set(more.map((r) => r.spot.hash)),
  };
}

/** What dev mode reads beside the map: the parts of its view that come from
 * requests. */
export type DevMore = Omit<DevView, "on" | "undealt" | "pinned">;

/** The map, rows and doors to draw, and the view of dev mode with `more`:
 * the seed's own with no `pins`, or in dev mode every pinnable check's. */
export function drawMap(
  on: boolean,
  state: MapState,
  rows: Row[],
  doors: DoorRow[],
  pins: PlandoPins | null,
  more: DevMore,
) {
  const pinned = (s: MapState) => new Set(s.pins.map((p) => p.hash));
  if (!pins) {
    const view: DevView = { on, undealt: new Set(), pinned: pinned(state) };
    return { state, all: rows, doors, view: { ...view, ...more } };
  }
  const dev = devMap(state, rows, doors, pins);
  const view = { on, undealt: dev.undealt, pinned: pinned(dev.state) };
  return {
    state: dev.state,
    all: dev.rows,
    doors: dev.doors,
    view: { ...view, ...more },
  };
}

/** `drawn` with why dev mode couldn't draw what it meant to, if it
 * couldn't. */
export const withError = (
  drawn: ReturnType<typeof drawMap>,
  error: string | undefined,
) => ({ ...drawn, error });
