import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  type ChecksEvent,
  type ChecksState,
  commands,
  type DoorRow,
  type Elsewhere,
  events,
  type Held,
  type HintSource,
  type Mark,
  type MarkEvent,
  type Row,
  type StandingEvent,
} from "@/bindings";
import { call, message } from "@/lib/api";
import {
  type AreaHint,
  heldByCheck,
  hintsByArea,
  readInGame,
} from "@/lib/checks/hints";
import {
  flip,
  isCounted,
  isDone,
  markKnown,
  rehint,
  restand,
  update,
} from "@/lib/checks/rows";
import { once } from "@/stores/once";
import { bootOpen, onTracked, trackedSource } from "@/stores/tracked";

/** The open run's checks: kept current by the backend's events while it
 * plays, else read from its last save, as an agent's run always is. Kept outside the views, so the
 * sidebar can count them. */
interface Checks {
  /** The checks have come from the backend. */
  loaded: boolean;
  /** The run's seed's history entry, once it has one. */
  id: number | null;
  /** Every check of the run's seed, as the backend last sent it. */
  rows: Row[];
  /** The Skulltulas and heart pieces the seed leaves unshuffled, for the
   * map alone: they're none of its checks, so nothing counts them. */
  unshuffled: Row[];
  /** The seed's shuffled doors, none with the setting off. */
  doors: DoorRow[];
  /** What Link starts with in the seed. */
  start: Held[];
  /** Its hints, gossip stones' and tellers', what each says withheld until
   * read. */
  hints: HintSource[];
  /** The room's hints at its items in other worlds. */
  elsewhere: Elsewhere[];
  /** The game maps logic says Link can't get into with what he holds, the
   * child's then the adult's. None with no logic. */
  unreached: Unreached;
  /** The check whose detail shows, by hash. */
  picked: string | null;
  /** How many rows are done, kept in step with `rows`. */
  done: number;
  /** How many rows there are, kept in step with `rows`. */
  total: number;
  /** What the read hints say by area, kept in step with `rows` and
   * `hints`. An area's list stays the same while its hints do. */
  areaHints: Record<string, AreaHint[]>;
  /** The item each check holds that a read hint names, by the check's hash,
   * kept in step with `hints`. */
  held: Record<string, string>;
  /** Why the last load failed. Rows already loaded stay on screen. */
  error?: string;
}

/** The game maps out of reach, the child's then the adult's. */
type Unreached = ChecksState["unreached"];

/** No maps out of reach: no logic to say. */
const NONE_UNREACHED: Unreached = [[], []];

/** The checks store. Start it with {@link init}. */
export const useChecks = create<Checks>()(
  dotPath(
    (): Checks => ({
      loaded: false,
      id: null,
      rows: [],
      unshuffled: [],
      doors: [],
      start: [],
      hints: [],
      elsewhere: [],
      unreached: NONE_UNREACHED,
      picked: null,
      done: 0,
      total: 0,
      areaHints: {},
      held: {},
    }),
  ),
);

useChecks.subscribePath("rows", (rows) => {
  const counted = rows.filter(isCounted);
  useChecks.setPath("done", counted.filter(isDone).length);
  useChecks.setPath("total", counted.length);
});

/** Works the area hints out again from the rows and hints. */
const rehintAreas = () =>
  useChecks.setPath("areaHints", (last) => {
    const { hints, rows } = useChecks.getState();
    return hintsByArea(hints, rows, last);
  });
useChecks.subscribePath("rows", rehintAreas);
useChecks.subscribePath("hints", rehintAreas);
useChecks.subscribePath("hints", (hints) =>
  useChecks.setPath("held", heldByCheck(hints)),
);

/** Changes every row by `change`: the seed's, and those it leaves
 * unshuffled. */
const changeAll = (change: (rows: Row[]) => Row[]) => {
  useChecks.setPath("rows", change);
  useChecks.setPath("unshuffled", change);
};

/** The row of check `hash`, one the seed leaves unshuffled too. */
export function rowAt(s: Checks, hash: string | null) {
  const at = (r: Row) => r.spot.hash === hash;
  return s.rows.find(at) ?? s.unshuffled.find(at);
}

/** Ticks or unticks the check an event names. */
const apply = (event: ChecksEvent) => changeAll((rows) => flip(rows, event));

/** Puts a mark on its check's row, or clears it. */
const remark = ({ hash, mark }: Pick<MarkEvent, "hash" | "mark">) =>
  useChecks.setPath("rows", (rows) => update(rows, hash, { mark }));

/** Takes the statuses logic changed, and the maps it says are out of
 * reach. */
const stand = ({ statuses, unreached }: StandingEvent) => {
  changeAll((rows) => restand(rows, statuses));
  useChecks.setPath("unreached", unreached);
};

/** Events that came while a load ran, held for after it. */
let early: (() => void)[] | undefined;

/** Takes an event of seed `seed` now, or after the load that's running.
 * One for another seed than the one shown, which plays while this run
 * doesn't, is dropped. So is every one while an agent's run is open, whose
 * seed may be the one playing. */
const take = (seed: number, event: () => void) => {
  const ours = () => !bootOpen() && useChecks.getState().id === seed && event();
  if (early) early.push(ours);
  else ours();
};
/** The last doors sent while a load ran, which win over the load's. */
let earlyDoors: { seed: number; doors: DoorRow[] } | undefined;

/** Loads the open run's checks. The old rows stay until the new ones
 * come, and only the latest load is taken. */
export async function load() {
  const held: (() => void)[] = [];
  early = held;
  try {
    const { id, rows, unshuffled, doors, start, hints, elsewhere, unreached } =
      await call(commands.checksState(trackedSource()));
    if (early !== held) return;
    useChecks.setState((s) => ({
      ...s,
      loaded: true,
      id,
      rows,
      unshuffled,
      start,
      hints,
      elsewhere,
      unreached,
      picked: s.id === id ? s.picked : null,
      doors: !bootOpen() && earlyDoors?.seed === id ? earlyDoors.doors : doors,
    }));
    useChecks.setPath("error", undefined);
    for (const event of held) event();
  } catch (e) {
    if (early === held) useChecks.setPath("error", message(e));
  }
  if (early === held) {
    early = undefined;
    earlyDoors = undefined;
  }
}

/** Listens for flips and loads again whenever the open run, its seed, or
 * whether it plays changes. Stopping undoes both. */
const started = once(async () => {
  // Listen first, then load: a flip is safe to apply twice.
  const unlisten = await events.checksEvent.listen(({ payload }) =>
    take(payload.seed, () => apply(payload)),
  );
  const unlistenKnown = await events.knownEvent.listen(({ payload }) =>
    take(payload.seed, () =>
      useChecks.setPath("rows", (rows) => markKnown(rows, payload.hashes)),
    ),
  );
  // A mark made in another window: this one's own is already on the row.
  const unlistenMark = await events.markEvent.listen(({ payload }) =>
    take(payload.seed, () => remark(payload)),
  );
  const unlistenStanding = await events.standingEvent.listen(({ payload }) =>
    take(payload.seed, () => stand(payload)),
  );
  const unlistenHints = await events.roomHintsEvent.listen(({ payload }) =>
    take(payload.seed, () => {
      useChecks.setPath("rows", (rows) => rehint(rows, payload.hints));
      useChecks.setPath("elsewhere", payload.elsewhere);
    }),
  );
  const unlistenRead = await events.hintReadEvent.listen(({ payload }) =>
    take(payload.seed, () =>
      useChecks.setPath("hints", (h) => readInGame(h, payload)),
    ),
  );
  const unlistenDoors = await events.doorsEvent.listen(({ payload }) => {
    if (bootOpen()) return;
    if (early) earlyDoors = payload;
    else if (useChecks.getState().id === payload.seed)
      useChecks.setPath("doors", payload.doors);
  });
  const unsubscribe = onTracked(() => void load());
  await load();
  return () => {
    unlisten();
    unlistenKnown();
    unlistenMark();
    unlistenStanding();
    unlistenHints();
    unlistenRead();
    unlistenDoors();
    unsubscribe();
    early = undefined;
    earlyDoors = undefined;
  };
});

export const { init, stop } = started;

/** Marks the check (skipped, a note, or none) on the run's seed.
 * Throws what saving failed with. */
export async function mark(hash: string, mark: Mark | null) {
  const { id } = useChecks.getState();
  if (id === null) return;
  await call(commands.checksMark(id, hash, mark));
  remark({ hash, mark });
}

/** Guesses the dungeon behind a door on the run's seed, or clears the
 * guess. Throws what saving failed with. */
export async function pick(door: string, dungeon: string | null) {
  const { id } = useChecks.getState();
  if (id === null) return;
  await call(commands.checksPick(id, door, dungeon));
  useChecks.setPath("doors", (doors) =>
    doors.map((d) => (d.id === door ? { ...d, pick: dungeon } : d)),
  );
}

/** Marks a hint read, showing what it says, or unread again. Throws
 * what saving failed with. */
export async function readHint(name: string, read: boolean) {
  const { id } = useChecks.getState();
  if (id === null) return;
  const says = await call(commands.checksReadHint(id, name, read));
  useChecks.setPath("hints", (hints) =>
    hints.map((h) => (h.name === name ? { ...h, read, says } : h)),
  );
}

/** Takes a flag's new label, set from Live or from here. Blank drops it. */
export const relabel = (flag: number, label: string) =>
  useChecks.setPath("rows", (rows) =>
    rows.map((r) => (r.flag === flag ? { ...r, label: label || null } : r)),
  );
