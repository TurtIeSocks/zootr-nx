import { Channel } from "@tauri-apps/api/core";
import { useMemo } from "react";
import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  type Build,
  commands,
  type End,
  type ModNote,
  type Scope,
  type SharedBuild,
  STEPS,
  type Status,
  type Step,
  type StepEvent,
  type View,
} from "@/bindings";
import { call, keep, message } from "@/lib/api";
import { blocked, DUMP_GONE, NEED_DUMP, unbuildable } from "@/lib/config";
import {
  NO_PANES,
  named,
  paneChanges,
  resetPane,
  type Source,
} from "@/lib/drift";
import { settingsChanges } from "@/lib/settings";
import { logError, toast } from "@/lib/toast";
import { useConfig } from "@/stores/config";
import { saveDraft, useDraft } from "@/stores/draft";
import { once } from "@/stores/once";

/** A step of a generate run, as the New Seed card lists it. */
export interface StepRow {
  step: Step;
  /** What it's doing now, or did last. */
  detail: string;
  /** Its time once it ended, null while it runs. */
  secs: number | null;
  /** When it started, by `Date.now()`, for its live timer. */
  started: number;
}

/** A step's name, capitalized. */
export function stepName(step: Step) {
  const name = STEPS.find((s) => s.step === step)?.name ?? step;
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** The running or last generate run. */
export interface Steps {
  rows: StepRow[];
  /** How it ended, once it has. */
  end: End | null;
  /** Its whole time, once it ended. */
  secs: number;
  /** How many steps a run of its kind takes, for its progress. */
  total?: number;
  /** It installs an Archipelago slot, so its steps show in that folder. */
  ap?: boolean;
  /** What a stop left, in the stop's words. */
  stopped?: string;
  /** The playthrough it runs for and how its toast words it, where that
   * isn't a seed being made. */
  of?: { run: string; working?: string; done?: string };
  /** Why the run failed, for the step list to say. */
  failure?: string;
}

/** What reading a share string came to: on its way, what it holds, or why
 * it isn't one. */
export type ShareRead =
  | { kind: "reading" }
  | { kind: "code"; shared: SharedBuild }
  | { kind: "bad"; error: string };

/** What a Play button or menu asks before it launches. */
export interface PlayAsk {
  /** The target whose game build lacks the installed hook patch, while the
   * question about it is open. */
  target?: string;
  /** How many settings changed since the seed, while the question about
   * them is open. */
  changes?: number;
}

/** The targets' status, the seed history, and the actions that write them. */
interface Seeds {
  /** Status and history have been read once. */
  loaded: boolean;
  /** Whether the game dump and each target are there, and which run. */
  status: Status;
  /** The installed seed and every one generated. */
  history: View;
  /** An action is running. */
  busy: boolean;
  /** Why the last status and history read failed, until one works. Shown
   * only where nothing else can be: the load. A failed action is a toast. */
  pollError?: string;
  /** Why nothing can be installed right now, or "" when something can. */
  blocked: string;
  /** Why no seed can be built right now, even for History alone. */
  unbuildable: string;
  /** A target's game is running. */
  running: boolean;
  /** The running or last generate run's steps, or null before the first. */
  steps: Steps | null;
  /** A seed is being generated, so it can be stopped. */
  generating: boolean;
  /** Whose step lists are on screen: a run's id, or "" for a list of no
   * run's (a target's rebuild). A run toasts while its own isn't. */
  listed: string[];
  /** Stop was pressed and the run hasn't ended yet. */
  stopping: boolean;
  /** The target `steps` rebuilt, or null when they generated a seed. */
  rebuilt: string | null;
  /** What the last generated seed's mods lost to the seed or each other. */
  modNotes: ModNote[];
  /** The History entry being installed, or null while none is. */
  installing: number | null;
  /** What each Play button or menu asks before it launches, by its own key,
   * so its click and its dialogs share it. */
  asks: Record<string, PlayAsk>;
  /** The latest read of each share string typed into a seed box, by the
   * string, so the box and the button that waits on it select the one. */
  shares: Record<string, ShareRead>;
}

/** The seeds store. Start it with {@link init}. */
export const useSeeds = create<Seeds>()(
  dotPath(
    (): Seeds => ({
      loaded: false,
      status: { game: false, targets: [] },
      history: { installed: null, entries: [], ap_refresh: false },
      busy: false,
      blocked: "",
      unbuildable: "",
      running: false,
      listed: [],
      steps: null,
      generating: false,
      stopping: false,
      rebuilt: null,
      modNotes: [],
      installing: null,
      asks: {},
      shares: {},
    }),
  ),
);

/** Whether the target named `name` is running. */
export const useTargetRunning = (name: string | undefined) =>
  useSeeds((s) => s.status.targets.some((t) => t.name === name && t.running));

/** How many settings and pane entries differ from the draft `source` keeps:
 * what its row shows, over the panes it names. Worked out in the row, only
 * while the list shows, never on each settings change: across a long history
 * that took tens of milliseconds a keystroke. */
export function useDiffCount(source: Source) {
  const schema = useConfig((s) => s.schema);

  const config = useDraft((s) => s.config);

  return useMemo(
    () =>
      settingsChanges(schema, source.settings, config.settings).length +
      paneChanges(named(source, config), config).length,
    [schema, config, source],
  );
}

/** Works out `blocked`, `unbuildable` and `running` from status and the
 * config. */
function derive() {
  const { config } = useConfig.getState();
  const { status } = useSeeds.getState();
  useSeeds.setPath("blocked", blocked(status, config));
  useSeeds.setPath("unbuildable", unbuildable(status, config));
  useSeeds.setPath(
    "running",
    status.targets.some((t) => t.running),
  );
}
useSeeds.subscribePath("status", derive);
useConfig.subscribePath("schema", derive);
useConfig.subscribePath("config", derive);

/** Reads status and history again. Unchanged ones keep their identity, so
 * nothing redraws. */
export async function refresh() {
  try {
    const [status, history] = await Promise.all([
      call(commands.status()),
      call(commands.history()),
    ]);
    useSeeds.setPath("status", keep(status));
    useSeeds.setPath("history", keep(history));
    useSeeds.setPath("loaded", true);
    useSeeds.setPath("pollError", undefined);
  } catch (e) {
    // The log's repeat rule keeps a poll that fails over and over to a line.
    logError(e, "Couldn't read the status and history");
    useSeeds.setPath("pollError", message(e));
  }
}

/** How often status and history are read: a game can start or stop at any
 * time, and a seed made outside the app lands in history. */
const POLL_MS = 2000;

/** Reads status and history now, then every {@link POLL_MS}, on focus,
 * and whenever the config is saved. */
const started = once(async () => {
  await refresh();
  const poll = setInterval(refresh, POLL_MS);
  // A saved config changes what status reports, such as the game dump.
  const unsubscribe = useConfig.subscribePath("config", () => void refresh());
  const focus = () => void refresh();
  window.addEventListener("focus", focus);
  return () => {
    clearInterval(poll);
    unsubscribe();
    window.removeEventListener("focus", focus);
  };
});

export const { init, stop } = started;

/** What the last action failed with, for a caller that has to say why. */
let lastFailure: string | undefined;

/** Failures a step list on screen already says, so they aren't toasted. */
const listedFailures = new WeakSet<object>();

/** Whose steps `steps` are, as a step list on screen lists them. */
export const stepsOf = (steps: Steps) => steps.of?.run ?? "";

/** Whether the running or last run's own step list is on screen. */
export function isListed() {
  const { steps, listed } = useSeeds.getState();
  return !!steps && listed.includes(stepsOf(steps));
}

/** Runs a write, then reads what it changed. Says whether the write
 * worked. A failure is a toast, unless the run's step list is on screen or
 * the caller is `quiet` and says why itself. */
export async function run(action: () => Promise<unknown>, quiet = false) {
  useSeeds.setPath("busy", true);
  lastFailure = undefined;
  try {
    await action();
    await refresh();
    return true;
  } catch (e) {
    lastFailure = message(e);
    const listed = typeof e === "object" && e && listedFailures.has(e);
    if (!listed && !quiet) toast.error(e);
    return false;
  } finally {
    useSeeds.setPath("busy", false);
  }
}

/** `steps` with `event` applied. Detail and an end land on the last row,
 * the step running. */
export function stepped(steps: Steps, event: StepEvent): Steps {
  const last = (row: Partial<StepRow>) =>
    steps.rows.map((r, i) =>
      i === steps.rows.length - 1 ? { ...r, ...row } : r,
    );
  switch (event.kind) {
    case "began": {
      const row = {
        step: event.step,
        detail: "",
        secs: null,
        started: Date.now(),
      };
      return { ...steps, rows: [...steps.rows, row] };
    }
    case "detail":
      return { ...steps, rows: last({ detail: event.text }) };
    case "ended":
      return {
        ...steps,
        rows: last({ detail: event.detail, secs: event.secs ?? 0 }),
      };
    case "end":
      return { ...steps, end: event.end, secs: event.secs ?? 0 };
  }
}

/** What a run is, for its steps. */
interface Run {
  /** How many steps its kind takes. */
  total: number;
  /** The target it rebuilds, for a rebuild. */
  rebuilt?: string | null;
  /** It installs an Archipelago slot. */
  ap?: boolean;
}

/** Sends a generate run's command a channel its steps come back on. A stop
 * isn't an error: its words go with the steps. The command's answer can
 * beat the channel's last event, so a stop is also told by its words,
 * which `Stopped` in zootr's progress module always starts with. Says
 * whether the run finished rather than stopped. */
export async function stepping(
  send: (steps: Channel<StepEvent>) => Promise<unknown>,
  { total, rebuilt = null, ap }: Run,
): Promise<boolean> {
  const channel = new Channel<StepEvent>((event) =>
    useSeeds.setPath("steps", (s) => s && stepped(s, event)),
  );
  useSeeds.setPath("steps", { rows: [], end: null, secs: 0, total, ap });
  useSeeds.setPath("rebuilt", rebuilt);
  useSeeds.setPath("modNotes", []);
  useSeeds.setPath("generating", true);
  try {
    await send(channel);
    return true;
  } catch (e) {
    const text = message(e);
    const stopped =
      useSeeds.getState().steps?.end?.kind === "stopped" ||
      text.startsWith("Stopped");
    if (!stopped) {
      useSeeds.setPath("steps.failure", text);
      if (isListed() && typeof e === "object" && e) listedFailures.add(e);
      throw e;
    }
    useSeeds.setPath("steps.stopped", text);
    return false;
  } finally {
    useSeeds.setPath("generating", false);
    useSeeds.setPath("stopping", false);
  }
}

/** The steps of a run that builds a seed and installs it, or installs one
 * again: every step up to installing. */
export const installed = () =>
  STEPS.findIndex((s) => s.step === "installing") + 1;

/** Generates a seed and installs it, or with `install` false only adds it
 * to History. `seed` is typed in, or null for random. */
export const generate = (seed: string | null, install = true) =>
  run(() =>
    stepping(
      async (steps) => {
        const made = await call(commands.generate(seed, install, steps));
        useSeeds.setPath("modNotes", made.custom_files);
      },
      {
        total: install ? installed() : installed() - 1,
      },
    ),
  );
/** Installs one slot of an Archipelago multiworld from its `.apznx`. */
export const generateAp = (path: string) =>
  run(() =>
    stepping((steps) => call(commands.generateAp(path, steps)), {
      total: installed(),
      ap: true,
    }),
  );
/** Installs a history entry to every target. Says whether it finished. */
export async function install(id: number, quiet = false) {
  useSeeds.setPath("installing", id);
  let done = false;
  try {
    await run(async () => {
      done = await stepping((steps) => call(commands.install(id, steps)), {
        total: 1,
      });
    }, quiet);
    return done;
  } finally {
    useSeeds.setPath("installing", null);
  }
}

/** Before Play: reinstalls an Archipelago seed another version installed,
 * so its mod is this version's. Throws why it failed. */
export async function refreshAp() {
  const { history } = useSeeds.getState();
  const id = history.installed?.id;
  if (!history.ap_refresh || id === undefined) return;
  if (await install(id, true)) return;
  throw new Error(lastFailure ?? "The reinstall was stopped");
}
/** Rebuilds a target's game, its output in the step log, and says whether
 * it finished rather than stopped. Throws why it failed, or why the build
 * still lacks the installed hook patch. */
export async function rebuild(name: string) {
  useSeeds.setPath("busy", true);
  try {
    return await stepping((steps) => call(commands.rebuild(name, steps)), {
      total: 1,
      rebuilt: name,
    });
  } finally {
    useSeeds.setPath("busy", false);
    await refresh();
  }
}
/** Asks the seed being generated, or the game being rebuilt, to stop. */
export async function stopGenerate() {
  useSeeds.setPath("stopping", true);
  await commands.stopGenerate();
}
/** Takes the mod off every target. */
export const uninstall = () => run(() => call(commands.uninstall()));
/** The panes a draft covers, beside the settings. */
const PANES = ["colors", "audio", "plando", "locations"] as const;

/** Makes the draft `source` keeps the current one: its settings, pins,
 * colors and music. A pane it says nothing about — a built-in's, or a
 * favorite saved before the panes were kept — stays exactly as it is. `null`
 * is the defaults, everything cleared. Locked palettes keep their picks. */
export const takeDraft = (scope: Scope, source: Source | null) =>
  run(() =>
    saveDraft(
      (c) => ({
        settings: source?.settings ?? {},
        ...Object.assign(
          {},
          ...PANES.map((pane) =>
            resetPane(pane, named(source ?? NO_PANES, c))(c),
          ),
        ),
      }),
      scope,
    ),
  );

/** A target's build status, for a game that bakes the hook patch in when
 * it's built. */
export const useBuild = (name: string | undefined) =>
  useSeeds((s) => s.status.targets.find((t) => t.name === name)?.build);

/** Whether the game would run another hook than the installed one, or
 * none until the player accepts it. */
export const stale = (build: Build | null | undefined) =>
  build?.status.kind === "stale" ||
  build?.status.kind === "refused" ||
  build?.status.kind === "unaccepted";

/** Why there's no game dump to read, or "" when there is one. */
export function useNoDump(): string {
  const found = useSeeds((s) => s.status.game);
  const named = useConfig((s) => !!s.config.game);

  return found ? "" : named ? DUMP_GONE : NEED_DUMP;
}
