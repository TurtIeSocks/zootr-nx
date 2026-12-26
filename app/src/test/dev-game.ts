import { vi } from "vitest";
import type {
  Abilities,
  Ability,
  Cell,
  DevNear,
  DevState,
  DevSwitches,
  DevValue,
  GameClock,
  Goal,
  Intent,
  ItemsView,
  MeasureClick,
  Measured,
  MeasureEnd,
  PadButton,
} from "@/bindings";

/** The dev window's tests' stand-in for the game and the backend. Each
 * test file mocks `@/bindings` with `bindings` and the window module with
 * `fakeWindow`, and calls `fakeGame` (from `dev-window`) once. Nothing here
 * imports what imports `@/bindings`, so the mock can load it. */

type Result<T> = { status: "ok"; data: T } | { status: "error"; error: string };
export const ok = <T>(data: T): Promise<Result<T>> =>
  Promise.resolve({ status: "ok", data });
export const err = <T>(error: string): Promise<Result<T>> =>
  Promise.resolve({ status: "error", error });

/** What the game is doing, or undefined while it isn't running. */
export const game: { state: DevState | undefined } = { state: undefined };
/** What its clock reads, or null with no game to read. */
export const clock: { at: GameClock | null } = { at: null };

export const overlayPutDown = vi.fn(() => Promise.resolve(null));

/** The pages listening for the controller's presses. */
const pads = new Set<(e: { payload: { button: PadButton } }) => void>();
/** A press on the controller while the app hands it to the panel. */
export const padPress = (button: PadButton) => {
  for (const cb of pads) cb({ payload: { button } });
};

export const devTeleport = vi.fn((_p: string) => ok("sent"));
const placed = (
  actor: string,
  hash: string,
  label: string | null,
  x: number,
  check: string | null = null,
) => ({ actor, hash, label, check, pos: [x, 0, 0] });
/** Placed along x: Npc_A farthest from Link at the origin, Obj_A #2
 * nearest. */
export const devActors = vi.fn((_map: string) =>
  ok([
    placed("Npc_A", "1", null, 10),
    placed("Obj_A", "2", "Field_000", 5),
    placed("Obj_A", "3", null, 1),
  ]),
);
export const devLink = vi.fn(() => ok([0, 0, 0]));
export const devWarpTo = vi.fn((_at: number[]) => ok("warped"));
/** The live actors the game reads: none until a test sets them. */
export const devNearby = vi.fn(() => ok([] as DevNear[]));

/** The Hookshot's tier in the game's grid, which a click moves. */
export const held = { hookshot: 0 };
const cell = (
  label: string,
  tier: number,
  tiers: number,
  section: Cell["section"] = "Inventory",
): Cell => ({
  section,
  label,
  icon: label,
  glyph: "unknown",
  tier,
  tiers,
  count: null,
  row: null,
  hidden: false,
});
/** The grid as the game holds it: the Hookshot, and a Small Key in the
 * Dungeons section that sits on the right of a wide page. */
const grid = (): ItemsView => ({
  sections: [
    { section: "Inventory", column: 1, width: 6, shown: true },
    { section: "Dungeons", column: 2, width: 4, shown: true },
  ],
  cells: [
    cell("Hookshot", held.hookshot, 2),
    cell("Small Key", 0, 1, "Dungeons"),
  ],
  caps: [null, null],
  staged: [false, false],
  locked: [],
  bars: [],
  status: [],
});
export const devItems = vi.fn(() => ok(grid()));
export const devClick = vi.fn((_at: number, intent: Intent) => {
  const by = intent === "up" ? 1 : intent === "down" ? 2 : 0;
  held.hookshot = (held.hookshot + by) % 3;
  return ok(grid());
});
export const devWarp = vi.fn((actor: string, _side: string) =>
  ok(`warped beside ${actor}`),
);
export const devApply = vi.fn((_n: string) =>
  ok({ done: ["gave Item_A", "sent to X/Y"], held: [] as string[] }),
);
export const goal = (
  name: string,
  met: boolean,
  error: string | null = null,
): Goal => ({
  name,
  want: "true",
  now: error ? null : String(met),
  met,
  error,
});
export const goals: Partial<Record<string, Goal[]>> = {};
/** The one saved setup's name. */
export const setup = { name: "Well" };
export const saved: { expect: string; goals?: string[] } = { expect: "a lens" };
const info = (kind: string, input: DevValue["info"]["input"], more = {}) => ({
  kind,
  input,
  choices: [] as string[],
  default: null as string | null,
  ...more,
});
export const values: Record<string, DevValue> = {
  FakeHill_ArriveEntrance: {
    info: info("Bool", "choice", {
      choices: ["true", "false"],
      default: "false",
    }),
    game: true,
    live: "true",
    expr: null,
  },
  Step_FakeCastle: {
    info: info("Enum", "choice", {
      choices: ["NotReady", "Ready", "Step01", "Complete"],
      default: "NotReady",
    }),
    game: true,
    live: "Step01",
    expr: null,
  },
  "PlayerStatus.CurrentRupee": {
    info: info("Int", "number", { default: "0" }),
    game: true,
    live: "42",
    expr: null,
  },
  FakeFlag_CurrentMap: {
    info: info("String64", "text", { default: "" }),
    game: true,
    live: "FakeHill_Child",
    expr: null,
  },
  Fake_Array: {
    info: info("IntArray", "read"),
    game: true,
    live: "[1, 2]",
    expr: null,
  },
  Flag_A_Exp: {
    info: info("BoolExp", "read"),
    game: true,
    live: null,
    expr: "Step_A == Complete && !Flag_B",
  },
  Step_A: {
    info: info("Enum", "choice", {
      choices: ["NotReady", "Step01", "Complete"],
      default: "NotReady",
    }),
    game: true,
    live: "Step01",
    expr: null,
  },
};
export const devValue = vi.fn((name: string) =>
  values[name] ? ok(values[name]) : err<DevValue>(`no entry named ${name}`),
);
export const devSet = vi.fn((name: string, value: string) =>
  ok(`${name} = ${value}`),
);
export const devStep = vi.fn((quest: string, step: string) =>
  ok(`${quest} moved to ${step}`),
);
export const devGive = vi.fn((item: string, count: number) =>
  ok(`gave ${item} ×${count}`),
);
export const devAge = vi.fn(() => ok("now adult, to FakeHill_Adult/X"));
export const devSwitches = vi.fn((s: DevSwitches) => ok(s));
/** The fight Slay enemies runs. */
export const slaying = { on: false, killed: 0 };
export const devSlay = vi.fn((on: boolean | null) => {
  if (on !== null) slaying.on = on;
  return ok({ ...slaying });
});
export const devTime = vi.fn((_hour: number) => ok("set"));
export const play = vi.fn((_t: string) => ok(null));
/** The picked target's build status. */
export const build = { kind: "current" };

const ability = (
  id: string,
  name: string,
  more: Partial<Ability>,
): Ability => ({
  id,
  name,
  against: "gap",
  reach: null,
  counts: null,
  drop: null,
  height: 0,
  ...more,
});
/** What a made-up Link reaches: half as far again grown up. */
const abilities: Abilities = {
  child: [
    ability("jump", "Jump", { reach: 4, counts: 3 }),
    ability("hook", "Hookshot", { against: "straight", reach: 10, height: 1 }),
    ability("ledge", "Jump off an edge", { against: "leap" }),
    ability("dive", "Dive", { against: "water", reach: 3 }),
  ],
  adult: [
    ability("jump", "Jump", { reach: 6, counts: 5 }),
    ability("hook", "Hookshot", { against: "straight", reach: 10, height: 1 }),
    ability("ledge", "Jump off an edge", { against: "leap" }),
    ability("dive", "Dive", { against: "water", reach: 3 }),
  ],
};
/** The measurement as the backend holds it, and the windows told of it. */
const tape: { now: Measured | null } = { now: null };
const measuring = new Set<(e: { payload: Measured | null }) => void>();
/** Changes the measurement, telling every window. */
export const measure = (now: Measured | null) => {
  tape.now = now;
  for (const cb of measuring) cb({ payload: now });
  return ok(null);
};
/** Where Link stood on FakeHill, `x` m along. */
const end = (x: number): MeasureEnd => ({
  map: "FakeHill_Child",
  at: [x, 0, 0],
  floor: null,
  room: null,
});
/** A place clicked on a map, which has no height. */
const drawnAt = (
  map: string,
  { at: [x, z], floor, room }: MeasureClick,
): MeasureEnd => ({ map, at: [x, null, z], floor, room });
/** Starts at the origin. */
export const measureStart = vi.fn(() =>
  measure({
    map: "FakeHill_Child",
    child: true,
    drawn: false,
    from: end(0),
    to: null,
  }),
);
/** Stops 3.5 m along. */
export const measureStop = vi.fn(() =>
  measure(tape.now && { ...tape.now, to: end(3.5) }),
);

/** What the dev window picks from. */
export const OPTIONS = {
  places: [
    { place: "FakeTemple/Entrance", area: null, name: "Fake Temple" },
    {
      place: "FakeHill_Adult/FakeHill_FrontOfMarket",
      area: "Fake Hill",
      name: "Market Side",
    },
    {
      place: "FakeHill_Child/FakeHill_FrontOfMarket",
      area: "Fake Hill",
      name: "Market Side",
    },
    {
      place: "FakeKakariko_Child/FakeKakariko_FrontOfGate",
      area: "Fake Kakariko",
      name: "Gate Side",
    },
  ],
  spawns: [],
  items: ["Item_A", "Item_FakeBomb"],
  names: ["FakeFlag_IsChild", "Flag_B", ...Object.keys(values)],
  quests: { A: ["NotReady", "Step01", "Complete"] },
  common: {
    values: [
      {
        title: "Link",
        names: [{ label: "Rupees", name: "PlayerStatus.CurrentRupee" }],
      },
    ],
    quests: [{ title: "Main", names: [{ label: "Quest of A", name: "A" }] }],
  },
};

export const bindings = {
  commands: {
    devState: () =>
      game.state ? ok(game.state) : err("the game isn't running"),
    gameOptions: () => ok(OPTIONS),
    devTeleport: (p: string) => devTeleport(p),
    devActors: (m: string) => devActors(m),
    devLink: () => devLink(),
    devWarpTo: (at: number[]) => devWarpTo(at),
    devWarp: (a: string, s: string) => devWarp(a, s),
    devNearby: () => devNearby(),
    devItems: () => devItems(),
    itemsState: () =>
      ok({
        run: null,
        cells: [],
        options: { size: "Medium", background: "#000000", sections: [] },
        goals: [],
        game_art: true,
      }),
    itemsIcons: () => ok(null),
    devClick: (at: number, i: Intent) => devClick(at, i),
    devHide: (h: string[]) => ok(h),
    devApply: (n: string) => devApply(n),
    devValue: (n: string) => devValue(n),
    devSet: (n: string, v: string) => devSet(n, v),
    devStep: (q: string, s: string) => devStep(q, s),
    devGive: (i: string, c: number) => devGive(i, c),
    devAge: () => devAge(),
    devSwitches: (s: DevSwitches) => devSwitches(s),
    devSlay: (on: boolean | null) => devSlay(on),
    gameClock: () => (clock.at ? ok(clock.at) : err("the game isn't running")),
    devTime: (hour: number) => devTime(hour),
    devGoals: () => ok(goals),
    config: () =>
      ok({
        saved_tests: { [setup.name]: saved },
        targets: [{ name: "FakeNative" }],
      }),
    status: () =>
      ok({ targets: [{ name: "FakeNative", build: { status: build } }] }),
    play: (t: string) => play(t),
    modesRefused: () => Promise.resolve({ game: null, beside: null }),
    overlayArranging: () => Promise.resolve(false),
    popOutMenu: () => Promise.resolve({ status: "ok", data: null }),
    overlayPutDown: () => overlayPutDown(),
    abilities: () => Promise.resolve(abilities),
    measured: () => Promise.resolve(tape.now),
    measureStart: () => measureStart(),
    measureStop: () => measureStop(),
    measureDraw: (
      map: string,
      child: boolean,
      from: MeasureClick,
      to: MeasureClick,
    ) =>
      measure({
        map,
        child,
        drawn: true,
        from: drawnAt(map, from),
        to: drawnAt(map, to),
      }),
    measureClear: () => measure(null),
  },
  events: {
    itemsEvent: { listen: () => Promise.resolve(() => {}) },
    measureChanged: {
      listen: (cb: (e: { payload: Measured | null }) => void) => {
        measuring.add(cb);
        return Promise.resolve(() => measuring.delete(cb));
      },
    },
    padPressed: {
      listen: (cb: (e: { payload: { button: PadButton } }) => void) => {
        pads.add(cb);
        return Promise.resolve(() => pads.delete(cb));
      },
    },
  },
};

/** The game running on FakeHill as a child, infinite health on, and the
 * fixtures as they start. */
export function resetGame() {
  game.state = {
    map: "FakeHill_Child",
    child: true,
    loading: false,
    event: false,
    switches: { health: true, magic: false, resources: false },
  };
  clock.at = { hour: 14, minute: 32 };
  for (const name of Object.keys(goals)) delete goals[name];
  setup.name = "Well";
  delete saved.goals;
  build.kind = "current";
  held.hookshot = 0;
  measure(null);
  Object.assign(slaying, { on: false, killed: 0 });
  devNearby.mockImplementation(() => ok([]));
}

/** Tauri's window, which the dev panel asks nothing of. */
export const fakeWindow = {
  getCurrentWindow: () => ({ label: "dev" }),
};
