import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands, type OpenedBy } from "@/bindings";
import { call, message } from "@/lib/api";
import { reach } from "@/lib/map/steps";
import { load as loadChecks, useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { load as loadMap } from "@/stores/map";
import { once } from "@/stores/once";
import { installed, run, stepping, useSeeds } from "@/stores/seeds";

/** The Dev map's bench seed, as the backend holds it, and where the view
 * of it stands. The pins themselves are the map's and the checks' stores',
 * which load the bench while the Dev map shows. */
interface Bench {
  /** The bench seed is on the map: shuffled, and the map and the checks
   * loaded for it. */
  ready: boolean;
  /** The sphere the slider is at: 0 is the start. */
  step: number;
  /** The slider steps through the hero's checks alone. */
  hero: boolean;
  /** The arrows are every one that opened the round the slider lights
   * next, and not the picked check's chain. */
  everything: boolean;
  /** What opened the picked check, back to the start: the chain the arrows
   * and the card draw. Empty where the pick is no check on the seed. */
  chain: OpenedBy[];
  /** What opened each check of the round the slider lights next, asked
   * only while `everything` is on. */
  round: OpenedBy[];
  /** Frozen: a settings change marks it stale instead of reshuffling. */
  hold: boolean;
  /** The settings changed under a held bench. */
  stale: boolean;
  /** The seed number the bench holds, as the backend said it, so a change
   * shows what the settings did and not what the dice did. */
  seed: string | null;
  /** Bumped by the backend on each shuffle, 0 before the first. */
  version: number;
  /** How many rounds its playthrough numbers. */
  rounds: number;
  /** How long the last shuffle took. */
  millis: number;
  /** The version of the logic on disk the bench follows, once read. */
  logic: number | null;
  /** A shuffle is running. */
  shuffling: boolean;
  /** Why the last shuffle failed. */
  error?: string;
}

/** The bench store. Start it with {@link init}. */
export const useBench = create<Bench>()(
  dotPath(
    (): Bench => ({
      ready: false,
      step: 0,
      hero: false,
      everything: false,
      chain: [],
      round: [],
      hold: false,
      stale: false,
      seed: null,
      version: 0,
      rounds: 0,
      millis: 0,
      logic: null,
      shuffling: false,
    }),
  ),
);

/** How long a settings change waits for another before the bench follows. */
const PAUSE_MS = 300;

/** The draft settings the last shuffle began with, to tell on coming back
 * whether they changed while the Dev map was away. */
let shuffledWith: unknown;

/** The shuffles and the install, one after another: a second shuffle
 * finishing before the first would leave the older bench held. */
let queue: Promise<unknown> = Promise.resolve();
const serial = <T>(task: () => Promise<T>): Promise<T> => {
  const next = queue.then(task, task);
  queue = next.catch(() => {});
  return next;
};

const settings = () => useConfig.getState().config.settings;

/** Shuffles seed `seed`, or a new one, with the draft settings, then loads
 * the map and the checks for it. The backend keeps a held seed through a
 * shuffle, so a lock lifts for this one and goes back on. */
async function shuffle(seed: string | null) {
  const { hold, step } = useBench.getState();
  useBench.setState({ shuffling: true });
  try {
    shuffledWith = settings();
    if (hold) await commands.benchHold(false);
    const info = await call(commands.benchShuffle(seed)).finally(async () => {
      if (hold) await commands.benchHold(true);
    });
    useBench.setState({
      seed: info.seed,
      version: info.version,
      rounds: info.rounds,
      millis: info.millis,
      stale: false,
      step: Math.min(step, info.rounds),
      error: undefined,
    });
    await Promise.all([loadChecks(), loadMap()]);
  } catch (e) {
    useBench.setState({ error: message(e) });
  } finally {
    useBench.setState({ shuffling: false });
  }
}

/** Rolls a new seed. */
export const roll = () => serial(() => shuffle(null));

/** The reshuffle asked for that hasn't begun. */
let waiting: Promise<void> | undefined;

/** Shuffles the seed held again, with the settings and logic as they are
 * once it begins: one asked for while another waits is that one. */
export function redo() {
  waiting ??= serial(() => {
    waiting = undefined;
    return shuffle(useBench.getState().seed);
  });
  return waiting;
}

/** The pending follow, set by a change and run once it has stood still. */
let timer: ReturnType<typeof setTimeout> | undefined;

/** The settings or the logic changed: the bench shuffles the seed held
 * again once the change has stood still, or while held says it's stale. */
function follow() {
  clearTimeout(timer);
  if (useBench.getState().hold) {
    useBench.setState({ stale: true });
    return;
  }
  timer = setTimeout(() => void redo(), PAUSE_MS);
}

/** Notes the version of the logic on disk. A change from the one before
 * follows like a settings change does; the first read is the one the
 * bench was shuffled with. */
export function followLogic(version: number) {
  const { logic } = useBench.getState();
  useBench.setState({ logic: version });
  if (logic !== null && logic !== version) follow();
}

/** Holds the bench, or lets it go: letting go takes any change that came
 * meanwhile. */
export async function lock(on: boolean) {
  useBench.setState({ hold: on });
  await commands.benchHold(on);
  if (!on && useBench.getState().stale) await redo();
}

/** Moves the slider to step `step`. */
export const setStep = (step: number) => useBench.setState({ step });

/** Steps through every round, or through the hero's checks alone. */
export const setHero = (hero: boolean) => useBench.setState({ hero, step: 0 });

/** Draws the arrows of every check the next round opens, or the picked
 * check's chain alone. */
export const setEverything = (everything: boolean) =>
  useBench.setState({ everything });

/** What the last ask for the picked check's chain, and for the round's
 * arrows, was about, so a change to anything else doesn't ask again. */
let chainOf: string | undefined;
let roundOf: string | undefined;

/** The answers that came in order: one that comes in after a later ask
 * began is dropped. */
let chains = 0;
let rounds = 0;

/** Reads the chain of the picked check when it, or the seed, changed. A
 * pick that isn't a check on the seed (a stone, a room) has none. */
async function readChain() {
  const { rows, picked } = useChecks.getState();
  const hash = rows.find((r) => r.spot.hash === picked)?.spot.hash;
  const key = `${useBench.getState().version} ${hash}`;
  if (key === chainOf) return;
  chainOf = key;
  const asked = ++chains;
  try {
    const chain = hash ? await call(commands.benchOpened(hash)) : [];
    if (asked === chains) useBench.setState({ chain });
  } catch (e) {
    if (asked === chains) useBench.setState({ chain: [], error: message(e) });
  }
}

/** Reads what opened the round the slider lights next, while Everything is
 * on, when the round, or the seed, changed. */
async function readRound() {
  const { everything, step, hero, version } = useBench.getState();
  const next = everything
    ? reach(useChecks.getState().rows, step, hero).next
    : null;
  const key = `${version} ${next}`;
  if (key === roundOf) return;
  roundOf = key;
  const asked = ++rounds;
  try {
    const round =
      next === null ? [] : await call(commands.benchOpenedRound(next));
    if (asked === rounds) useBench.setState({ round });
  } catch (e) {
    if (asked === rounds) useBench.setState({ round: [], error: message(e) });
  }
}

/** Generates and installs the bench seed with its settings, as Generate
 * does, with the logic built into the app. */
export const install = () =>
  serial(() =>
    run(() =>
      stepping(
        async (steps) => {
          const made = await call(commands.benchInstall(steps));
          useSeeds.setPath("modNotes", made.custom_files);
        },
        { total: installed() },
      ),
    ),
  );

/** Shuffles a first bench seed, or takes what changed while the Dev map was
 * away, and follows the settings while it shows. */
const started = once(async () => {
  const { hold, version } = useBench.getState();
  await commands.benchHold(hold);
  const changed = version > 0 && settings() !== shuffledWith;
  if (version === 0) await roll();
  else if (changed && !hold) await redo();
  else {
    if (changed) useBench.setState({ stale: true });
    await Promise.all([loadChecks(), loadMap()]);
  }
  useBench.setState({ ready: true });
  const unsubscribes = [
    useConfig.subscribePath("config.settings", follow),
    useChecks.subscribePath("picked", readChain),
    useChecks.subscribePath("rows", () => {
      void readChain();
      void readRound();
    }),
    useBench.subscribe(() => void readRound()),
  ];
  void readChain();
  void readRound();
  return () => {
    for (const unsubscribe of unsubscribes) unsubscribe();
    clearTimeout(timer);
    chainOf = undefined;
    roundOf = undefined;
    useBench.setState({ ready: false, chain: [], round: [] });
  };
});

export const { init, stop } = started;
