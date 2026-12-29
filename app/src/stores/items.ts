import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  type Cell,
  commands,
  type DogLine,
  events,
  type Gate,
  type GoalLine,
  type ItemsState,
  type Placement,
  type Section,
  type TrackerOptions,
} from "@/bindings";
import { call, keep, message, same } from "@/lib/api";
import { TITLES } from "@/lib/items/layout";
import { toast } from "@/lib/toast";
import { once } from "@/stores/once";
import { bootOpen, onTracked, openSource, trackedRun } from "@/stores/tracked";
import { isMain } from "@/stores/ui";

/** Where the tiles' icons come from: zootr-nx's own, the dump's while
 * they build, or the dump's. */
export type Art = "fallback" | "building" | "game";

/** The tracker's options, every one filled in. */
export type Options = Required<TrackerOptions>;

/** `o` with defaults for what it leaves out. */
export const fullOptions = (o: TrackerOptions): Options => ({
  size: "Medium",
  background: "#18181b",
  missing: null,
  titles: true,
  gap: 12,
  sections: [],
  ...o,
});

/** The open run's grid and its options: live while it plays, else from
 * its last save. Every window gets the same events, so the tab and the pop
 * out agree. */
interface Items {
  /** The grid has come from the backend. */
  loaded: boolean;
  /** The run it's for, or `boot/` and an agent's run. */
  run: string | null;
  /** Every tile, in section and grid order. */
  cells: Cell[];
  /** Each gate's goal and how far Link is, by gate. A gate that waits on
   * no goal has none. */
  goals: Goals;
  /** Each dog of a seed that lists them, by name, in the list's order. */
  dogs: Record<string, DogLine>;
  /** Size, background and the sections' layout. */
  options: Options;
  /** Hidden sections, in a fixed order so a chip never moves while you
   * reach for it. */
  hidden: Section[];
  /** Where the tiles' icons come from. */
  art: Art;
  /** Why loading, building the icons or saving the options last failed. */
  error?: string;
}

/** The items store. Start it with {@link init}. */
export const useItems = create<Items>()(
  dotPath(
    (): Items => ({
      loaded: false,
      run: null,
      cells: [],
      goals: {},
      dogs: {},
      options: fullOptions({}),
      hidden: [],
      art: "fallback",
    }),
  ),
);

useItems.subscribePath("options.sections", (sections) =>
  useItems.setPath(
    "hidden",
    (Object.keys(TITLES) as Section[]).filter((s) =>
      sections.some((p) => p.section === s && !p.shown),
    ),
  ),
);

/** Keeps why something failed, for the tab to show. */
const fail = (e: unknown) => useItems.setPath("error", message(e));

/** The last state's `game_art`: the dump's icons are wanted. */
let wanted = false;

/** Follows `game_art`: zootr-nx's icons while it's off; once it turns on,
 * builds the dump's, falling back to zootr-nx's if that fails. */
function showArt(gameArt: boolean) {
  const was = wanted;
  wanted = gameArt;
  if (!gameArt) return useItems.setPath("art", "fallback");
  // Already built, building, or failed since it turned on.
  if (was) return;
  useItems.setPath("art", "building");
  call(commands.itemsIcons())
    .then(() => wanted && useItems.setPath("art", "game"))
    .catch((e) => {
      fail(e);
      useItems.setPath("art", "fallback");
    });
}

/** `next`'s cells, each the very one in `prev` while it holds the same
 * data, so a tile that didn't change keeps its cell and skips its redraw.
 * The list too, while no cell changed. */
const keepCells = (prev: Cell[], next: Cell[]) => {
  const kept = next.map((cell, i) => {
    const was = prev[i];
    return was && same(was, cell) ? was : cell;
  });
  return kept.length === prev.length && kept.every((c, i) => c === prev[i])
    ? prev
    : kept;
};

/** `next` as the options, the very ones in `prev` while they hold the same
 * data, and its sections too when only another option changed. */
const keepOptions = (prev: Options, next: Options): Options =>
  keep({ ...next, sections: keep(next.sections)(prev.sections) })(prev);

/** What the toast says once a gate's goal is met. */
export const AWAITS: Record<Gate, string> = {
  Bridge: "The bridge awaits",
  GanonsBossKey: "Ganon's Boss Key awaits",
  Win: "The hunt is won",
};

/** Each gate's goal line, by gate. */
type Goals = Partial<Record<Gate, GoalLine>>;

/** Toasts each goal `next` meets that `prev`, for the same run, didn't.
 * Only the main window does, so a pop out on stream shows none, and never
 * for an agent's run. */
function toastMet(prev: Items, run: string | null, next: GoalLine[]) {
  if (!prev.loaded || prev.run !== run || bootOpen()) return;
  const met = next.filter(
    ({ gate, progress }) => progress.met && !prev.goals[gate]?.progress.met,
  );
  if (met.length === 0 || !isMain()) return;
  for (const { gate } of met) toast.success(AWAITS[gate]);
}

/** Takes the backend's whole state. The first one clears why loading
 * failed before it. */
function put({ run, cells, goals, dogs, options, game_art }: ItemsState) {
  toastMet(useItems.getState(), run, goals);
  useItems.setState((s) => ({
    ...s,
    loaded: true,
    run,
    cells: keepCells(s.cells, cells),
    goals: keep<Goals>(
      Object.fromEntries(goals.map((line) => [line.gate, line])),
    )(s.goals),
    dogs: keep(Object.fromEntries(dogs.map((dog) => [dog.name, dog])))(s.dogs),
    options: keepOptions(s.options, fullOptions(options)),
    error: s.loaded ? s.error : undefined,
  }));
  showArt(game_art);
}

/** Whether a state for run `run` is the open run's. Outside a run, the
 * backend's pick is: the run playing, else the run played last. None sent
 * is an agent's run's. */
const ours = (run: string | null) => {
  if (bootOpen()) return false;
  const open = trackedRun();
  return open === null || open === run;
};

/** Loads the backend's state for the open run. The tab calls it again
 * while nothing has loaded, so a failed load at startup doesn't stick. */
export const load = () => {
  const asked = openSource();
  return call(commands.itemsState(asked))
    .then((s) => same(openSource(), asked) && put(s))
    .catch(fail);
};

/** Listens for the backend's state and loads it, again whenever the open
 * run, its seed, or whether it plays changes. Each state says whether to
 * build the dump's icons. A state for another run is dropped. */
const started = once(async () => {
  wanted = false;
  const unlisten = await events.itemsEvent.listen(
    ({ payload }) => ours(payload.run) && put(payload),
  );
  const unsubscribe = onTracked(() => void load());
  void load();
  return () => {
    unlisten();
    unsubscribe();
  };
});

export const { init, stop } = started;

/** How long option edits settle before they're saved, so dragging the
 * color picker saves once. */
const SETTLE_MS = 300;
/** The save waiting for the options to settle. */
let saving: ReturnType<typeof setTimeout> | undefined;

/** Shows `options` now and saves them once they settle, even if the tab
 * has closed by then. */
export function setOptions(options: Options) {
  useItems.setPath("options", options);
  clearTimeout(saving);
  saving = setTimeout(
    () => call(commands.itemsOptions(options)).catch(fail),
    SETTLE_MS,
  );
}

/** Lays the sections out as `sections`, saving them once they settle. */
export const setSections = (sections: Placement[]) =>
  setOptions({ ...useItems.getPath("options"), sections });
