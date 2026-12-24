import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  commands,
  type DevActor,
  type DevNear,
  type DevState,
  type DevSwitches,
  type DevValue,
  type GameClock,
  type GameOptions,
  type Goal,
  type ItemsView,
} from "@/bindings";
import { call, keep, message } from "@/lib/api";
import { type FullTest, full, fullTest } from "@/lib/config";
import { once } from "@/stores/once";

/** How often the game and the saved setups are read again. */
const POLL_MS = 1000;

/** What the game is doing, or why it can't be read. */
interface Game {
  state?: DevState;
  error?: string;
}

/** Live actors' last read: the live placed actors by distance from Link
 * then, kept in that order until the next read. When it was read is
 * `live.at`, apart, so a read that changes nothing leaves this as it was. */
export type LiveRead =
  | { status: "loading" }
  | { status: "ok"; map: string; list: DevNear[] }
  | { status: "error"; error: string };

/** The Items tab's grid as last read, why it couldn't be, or still
 * reading. */
export type GridRead =
  | { status: "loading" }
  | { status: "ok"; view: ItemsView }
  | { status: "error"; error: string };

/** A map's placed actors as its lists last read them, why they couldn't
 * be, or still reading. */
export type MapRead = {
  /** The map they were read for. */
  of: string | null;
} & (
  | { status: "loading" }
  | { status: "ok"; list: DevActor[] }
  | { status: "error"; error: string }
);

/** A read of `name`: what the game holds, or why it couldn't say. */
export interface ValueRead {
  name: string;
  value?: DevValue;
  error?: string;
}

/** An actor Live actors hid, hidden again after each load of its map. */
export interface HiddenActor {
  hash: string;
  actor: string;
  label: string | null;
  map: string;
}

/** Where Link stands, and on which map. */
export interface Spot {
  map: string;
  at: (number | null)[];
}

/** What a request is for, which picks its entry's icon. */
export type Kind =
  | "warp"
  | "hide"
  | "age"
  | "switch"
  | "slay"
  | "give"
  | "step"
  | "set"
  | "apply"
  | "play"
  | "time";

/** One request's result, as the activity line shows it. */
export interface Entry {
  kind: Kind;
  /** False when it failed. */
  ok: boolean;
  /** What the command said, or why it failed. Apply's has a line per
   * thing it did. */
  text: string;
  /** When it ended, in ms since the epoch. */
  at: number;
}

/** How many results the activity history keeps. */
export const HISTORY = 20;

/** The dev panel's window: the game, reread every second, and what it
 * offers. */
interface Dev {
  game: Game;
  /** Slay enemies runs, as last read. */
  slaying: boolean;
  /** What the game's clock reads: null with no game to read. */
  clock: GameClock | null;
  /** The game can be read, so requests can go. */
  ready: boolean;
  options: GameOptions;
  /** Why the options didn't load. */
  error?: string;
  tests: {
    /** The saved test setups, by name, once read. Read and written whole,
     * since a name may hold a dot. */
    setups: Record<string, FullTest>;
    /** The setups' names, sorted. */
    names?: string[];
    /** Each setup's goals as the game holds them. Unread while the game
     * can't be: the status already says why. */
    goals: Partial<Record<string, Goal[]>>;
    /** The goals that already held when each setup was last applied, by
     * name. */
    holds: Partial<Record<string, string[]>>;
  };
  /** The GameData value picked in Set. */
  gameValue: string;
  /** The last read of the name picked in Set. */
  valueRead?: ValueRead;
  /** Live actors: none of it kept once the app closes. */
  live: {
    read: LiveRead;
    /** When the last read came, in ms, or 0 before the first. */
    at: number;
    hidden: HiddenActor[];
  };
  /** The map's placed actors, read while a list of them shows. */
  placed: MapRead;
  /** The Items tab's grid as the game holds it, read while it shows. */
  grid: GridRead;
  /** Where Link stands now and on which map, read each poll while the game
   * is idle. A float the game couldn't read is null. */
  here?: Spot;
  /** {@link here} as the actor list's distances last took it: on Refresh,
   * and on each read while Follow is on. */
  link?: Spot;
  /** What is typed in the header's warp to a point: `x,y,z`. */
  warpTo: string;
  /** Every request's result, and the one running: one at a time across
   * the window. */
  activity: {
    /** The last `HISTORY` results, newest first. */
    log: Entry[];
    /** What the running request does, while one runs. */
    running: { kind: Kind; what: string } | null;
    /** Whether the last results are shown. */
    open: boolean;
  };
  /** The map of the last teleport that worked, and what its spot is
   * called. */
  lastWarp: { map: string; spot: string } | null;
  /** The target Play starts: the one picked in the main window. */
  target: string | null;
  /** Find anything is open. */
  palette: boolean;
  /** A tab was picked since the game stopped being read, so its list
   * shows in place of the not-running note. */
  browsing: boolean;
}

export const useDev = create<Dev>()(
  dotPath(
    (): Dev => ({
      game: {},
      slaying: false,
      clock: null,
      ready: false,
      gameValue: "",
      live: {
        read: { status: "loading" },
        at: 0,
        hidden: [],
      },
      placed: { of: null, status: "loading" },
      grid: { status: "loading" },
      warpTo: "",
      options: {
        places: [],
        spawns: [],
        items: [],
        names: [],
        quests: {},
        common: { values: [], quests: [] },
      },
      tests: { setups: {}, goals: {}, holds: {} },
      activity: { open: false, log: [], running: null },
      lastWarp: null,
      target: null,
      palette: false,
      browsing: false,
    }),
  ),
);

useDev.subscribePath("game.state", (state) =>
  useDev.setPath("ready", state !== undefined),
);
// The note shows again the next time the game stops.
useDev.subscribePath("ready", (ready) => {
  if (ready) useDev.setPath("browsing", false);
});
useDev.subscribePath("tests.setups", (setups) => {
  if (!setups) return;
  useDev.setPath("tests.names", Object.keys(setups).sort());
});

/** Reads what the game is doing, or why it can't be read. */
async function readGame() {
  try {
    const state = await call(commands.devState());
    useDev.setPath("game", keep<Game>({ state }));
  } catch (e) {
    useDev.setPath("game", keep<Game>({ error: message(e) }));
  }
  await slay(null).catch(() => undefined);
  const clock = await commands.gameClock();
  useDev.setPath("clock", clock.status === "ok" ? clock.data : null);
  void readHere();
}

/** How long after a failed read of Link's place the next waits. The hook
 * answers it while Link plays: one it doesn't take (a menu, a pause)
 * holds every other request for seconds. */
const HERE_RETRY_MS = 5000;
/** When a read of Link's place last failed. */
let hereFailed = 0;
/** A read of Link's place is out: the next poll skips its own. */
let hereReading = false;

/** Reads where Link stands, while the game is idle: loaded, no event, no
 * request running, and none of these reads out or failed just now. */
async function readHere() {
  const { game, activity } = useDev.getState();
  const state = game.state;
  if (!state || state.loading || state.event || activity.running) return;
  if (hereReading || Date.now() - hereFailed < HERE_RETRY_MS) return;
  hereReading = true;
  try {
    const at = await call(commands.devLink());
    // The same place keeps its object: a still Link redraws nothing.
    useDev.setPath("here", keep<Spot | undefined>({ map: state.map, at }));
  } catch {
    hereFailed = Date.now();
  } finally {
    hereReading = false;
  }
}

/** Reads the saved setups again, so edits to the config file show. A failed read
 * keeps the last ones. */
async function readTests() {
  const config = await call(commands.config()).catch(() => undefined);
  const goals = await call(commands.devGoals()).catch(() => ({}));
  const cfg = config && full(config);
  const saved = cfg?.saved_tests;
  if (cfg) useDev.setPath("target", cfg.picked ?? cfg.targets[0]?.name ?? null);
  const setups = saved
    ? Object.fromEntries(
        Object.entries(saved).map(([n, t]) => [n, fullTest(t)]),
      )
    : useDev.getState().tests.setups;
  useDev.setPath("tests.setups", keep(setups));
  useDev.setPath("tests.goals", keep(goals));
}

/** One poll: the game and the saved setups. */
const read = () => Promise.all([readGame(), readTests()]);

/** Loads the options once, then polls every `POLL_MS` until stopped. */
const started = once(async () => {
  call(commands.gameOptions())
    .then((options) => useDev.setPath("options", options))
    .catch((e) => useDev.setPath("error", message(e)));
  void read();
  const id = setInterval(read, POLL_MS);
  return () => clearInterval(id);
});

export const { init, stop } = started;

/**
 * Runs `req` unless a request is already running: one at a time across the
 * window. `what` names it as a verb phrase ("warp to X"), shown while it
 * runs and in why it failed. What it returns, or why it failed, becomes the
 * activity line's newest entry. Resolves true when it worked.
 */
export async function send(
  kind: Kind,
  what: string,
  req: () => Promise<string>,
): Promise<boolean> {
  if (useDev.getPath("activity.running")) return false;
  useDev.setPath("activity.running", { kind, what });
  let entry: Omit<Entry, "at">;
  try {
    entry = { kind, ok: true, text: await req() };
  } catch (e) {
    entry = { kind, ok: false, text: `Couldn't ${what}: ${message(e)}` };
  }
  useDev.setPath("activity", ({ open, log }) => ({
    open,
    log: [{ ...entry, at: Date.now() }, ...log].slice(0, HISTORY),
    running: null,
  }));
  return entry.ok;
}

/** Turns Slay enemies on or off, or only reads it with null, and shows
 * whether it runs. */
export async function slay(on: boolean | null) {
  const now = await call(commands.devSlay(on));
  useDev.setPath("slaying", now.on);
  return now;
}

/** Whether a request can go now: the game can be read and none is
 * running. */
export function useCanSend() {
  return useDev((s) => s.ready && !s.activity.running);
}

/** Sets one switch, keeping the rest as the game last held them, and shows
 * what the game read back. */
export async function setSwitches(name: keyof DevSwitches, value: boolean) {
  const now = await call(
    commands.devSwitches({
      ...useDev.getPath("game.state.switches"),
      [name]: value,
    }),
  );

  if (useDev.getPath("game.state")) {
    useDev.setPath("game.state.switches", now);
  }
  return now;
}
