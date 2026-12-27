import { useCallback, useEffect, useSyncExternalStore } from "react";
import { create } from "zustand";
import { dotPath } from "zustand-dot";
import type { Scope } from "@/bindings";
import { commands, type Draft } from "@/bindings";
import { call } from "@/lib/api";
import type { FullConfig, Settings } from "@/lib/config";
import { currentScope, runOf, useScope } from "@/lib/scope";
import { keptPicks } from "@/lib/section";
import { type Patch, patched } from "@/lib/settings";
import { type ConfigState, saveConfig, useConfig } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** A draft with every field present. */
export type FullDraft = Required<Draft>;

/** A draft with its missing fields at their defaults. */
export const fullDraft = (d: Draft = {}): FullDraft => ({
  settings: {},
  place: {},
  exclude: [],
  colors: {},
  audio: {},
  season: "vanilla",
  christmas_lights: false,
  overlays: [],
  music: [],
  n64_rom: null,
  no_randomizer_tab: false,
  ...d,
});

/** The config's fields a run keeps a draft of, as `Draft` names them. */
const DRAFT_KEYS: readonly string[] = Object.keys(fullDraft());

interface RunDrafts {
  /** Each run's draft, once read, by the run's id. */
  drafts: Record<string, FullDraft>;
}

/** The runs' drafts, as the backend last held them. */
export const useRunDrafts = create<RunDrafts>()(
  dotPath((): RunDrafts => ({ drafts: {} })),
);

const reading = new Map<string, Promise<FullDraft>>();

/** The draft of run `id`, read once and kept. */
export function loadDraft(id: string): Promise<FullDraft> {
  const kept = useRunDrafts.getState().drafts[id];
  if (kept) return Promise.resolve(kept);
  let read = reading.get(id);
  if (!read) {
    read = call(commands.runDraft(id))
      .then((d) => {
        const draft = fullDraft(d);
        useRunDrafts.setPath(`drafts.${id}`, draft);
        return draft;
      })
      .finally(() => reading.delete(id));
    reading.set(id, read);
  }
  return read;
}

/** Reads run `id`'s draft again and keeps it: for a seed built from a
 * share string, which put its settings in the run. A failed read leaves
 * what was kept. */
export async function refreshDraft(id: string) {
  const read = await commands.runDraft(id);
  if (read.status !== "ok") return;
  const draft = fullDraft(read.data);
  useRunDrafts.setPath(`drafts.${id}`, draft);
}

/** Drops what is kept of run `id`'s draft, so the next read asks again. */
export const forgetDraft = (id: string) =>
  useRunDrafts.setState((s) => {
    const { [id]: _, ...drafts } = s.drafts;
    return { drafts };
  });

/** `config` with `draft` laid over it, the same object for the same pair so
 * a selector returning it doesn't redraw. Kept per pair rather than in one
 * slot: two readers laying two drafts over the same config chase each other
 * out of a single slot, each re-deriving on every read. */
const overlaid = new WeakMap<FullConfig, WeakMap<FullDraft, FullConfig>>();

function overlay(config: FullConfig, draft: FullDraft): FullConfig {
  let byDraft = overlaid.get(config);
  if (!byDraft) {
    byDraft = new WeakMap();
    overlaid.set(config, byDraft);
  }
  const kept = byDraft.get(draft);
  if (kept) return kept;
  const merged = { ...config, ...draft };
  byDraft.set(draft, merged);
  return merged;
}

/** The config state with the draft of a run laid over its config. Outside
 * a run it is the state itself. */
function through(s: ConfigState, run: string | null, draft?: FullDraft) {
  return run === null ? s : { ...s, config: overlay(s.config, draft ?? EMPTY) };
}

const EMPTY = fullDraft();

/** Reads the draft of the scope around the component, through the config
 * state: `useDraft((s) => s.config.settings)`. Global is the config's
 * draft, a run's is read from the backend. */
export function useDraft<T>(select: (s: ConfigState) => T): T {
  return useDraftOf(runOf(useScope()), select);
}

/** Loads run `run`'s draft on mount without subscribing to it, so the
 * caller never redraws on a draft edit. Null loads nothing. */
export function useLoadDraft(run: string | null) {
  useEffect(() => {
    if (run !== null) void loadDraft(run).catch(() => {});
  }, [run]);
}

/** {@link useDraft} for run `run`'s draft, or Global's with null, whatever
 * scope is around the component. */
export function useDraftOf<T>(
  run: string | null,
  select: (s: ConfigState) => T,
): T {
  useLoadDraft(run);

  // Both stores are read inside the subscription, so the caller redraws
  // only when what it selected changes, not on every write to a run's
  // draft. Global has no draft of its own: a run's draft changing never
  // reaches it.
  const subscribe = useCallback(
    (notify: () => void) => {
      const stops = [useConfig.subscribe(notify)];
      if (run !== null) stops.push(useRunDrafts.subscribe(notify));
      return () => stops.forEach((stop) => void stop());
    },
    [run],
  );

  return useSyncExternalStore(subscribe, () => select(stateOf(run)));
}

/** The config state with run `run`'s draft laid over its config, as the
 * stores hold them now. */
const stateOf = (run: string | null) =>
  through(
    useConfig.getState(),
    run,
    run === null ? undefined : useRunDrafts.getState().drafts[run],
  );

/** The draft of `scope` as it is now, laid over the config, for code
 * outside a component. */
export function draftNow(scope: Scope = currentScope()): FullConfig {
  return stateOf(runOf(scope)).config;
}

/** What a draft change may be: the fields it sets, or worked out from the
 * draft laid over the config. Fields the draft doesn't keep, like the
 * saved sets, go to the config whatever the scope. */
export type DraftChange =
  Partial<FullConfig> | ((c: FullConfig) => Partial<FullConfig>);

/** The last run draft save still to finish. */
let queue: Promise<unknown> = Promise.resolve();

/** Saves a change to the draft of `scope`, the route's by default. Global
 * saves the config, as ever. Saves run one after another, and a change
 * given as a function is worked out from the draft the save before it
 * left. Returns what saving the config changed on its own, and throws
 * what saving failed with. */
export function saveDraft(
  change: DraftChange,
  scope: Scope = currentScope(),
): Promise<string[]> {
  const id = runOf(scope);
  if (id === null) return saveConfig(change);
  const run = async () => {
    const before = await loadDraft(id);
    const view = { ...useConfig.getState().config, ...before };
    const out = typeof change === "function" ? change(view) : change;
    const mine: Record<string, unknown> = {};
    const rest: Record<string, unknown> = {};
    for (const [key, value] of Object.entries(out))
      (DRAFT_KEYS.includes(key) ? mine : rest)[key] = value;
    if (Object.keys(mine).length > 0) {
      const draft = { ...before, ...mine } as FullDraft;
      await call(commands.runSaveDraft(id, draft));
      useRunDrafts.setPath(`drafts.${id}`, draft);
    }
    return Object.keys(rest).length > 0
      ? saveConfig(rest as Partial<FullConfig>)
      : [];
  };
  const save = queue.then(run);
  queue = save.catch(() => {});
  return save;
}

/** Saves the settings with `patch` laid over them, and remembers each pick
 * it replaced for the sections' All. */
export async function changeDraft(patch: Patch, scope?: Scope) {
  let before: Settings = {};
  const moved = await saveDraft((c) => {
    before = c.settings;
    return { settings: patched(c.settings, patch) };
  }, scope);
  const { schema } = useConfig.getState();
  useUi.setPath("settings.picks", (p) => keptPicks(p, schema, before, patch));
  return moved;
}
