import { useMemo } from "react";
import type { RunRow, SettingDef, Summary } from "@/bindings";
import type { FullConfig, Settings } from "@/lib/config";
import {
  NO_PANES,
  PANE_OF,
  type Pane,
  type PaneChange,
  paneChanges,
  resetChanges,
} from "@/lib/drift";
import { count } from "@/lib/format";
import { runOf, useScope } from "@/lib/scope";
import { type Change, isChanged, settingsChanges } from "@/lib/settings";
import { useDraft } from "@/stores/draft";
import { rowIn, useRunRow, useRuns } from "@/stores/runs";
import type { ResetTo } from "@/stores/ui";

/** What a draft differs in, and from what. */
export interface DriftView {
  changes: Change[];
  panes: PaneChange[];
  /** The seed it's measured from, or null for the defaults. */
  base: Summary | null;
  /** The base in words: "this seed", or the defaults'. */
  from: string;
}

/** What drift is measured from when there is no seed, as it is worded. */
export const DEFAULTS_FROM = "the default settings";

/** "since" a seed, "from" the defaults. */
export const driftSince = (from: string) =>
  from === DEFAULTS_FROM ? "from" : "since";

/** How many changes, and from what: "3 changes since this seed". */
export const driftWords = (n: number, from: string) =>
  `${count(n, "change")} ${driftSince(from)} ${from}`;

/** What a draft with nothing to be measured from differs in. */
const NO_DRIFT: DriftView = {
  changes: [],
  panes: [],
  base: null,
  from: DEFAULTS_FROM,
};

/** What drift was last worked out for, by the seed it was measured from, so
 * a page of settings that each ask for it works it out once per change.
 * Kept per seed and config rather than in one slot: two readers measuring
 * from two seeds, or one seed through two drafts, chase each other out of
 * a single slot, each re-deriving on every read and handing its selector a
 * new object every time. */
const measured = new WeakMap<
  Summary,
  WeakMap<FullConfig, { schema: SettingDef[]; view: DriftView }>
>();

/** What the draft `config` differs in from the seed of `row`. Global has
 * nothing to be measured from, and neither has a run before its seed. A
 * started run's Randomizer settings and pins are done: only its colors and
 * music can still change, and they are all that counts. */
export function measure(
  schema: SettingDef[],
  config: FullConfig,
  row: RunRow | undefined,
): DriftView {
  const seed = row?.seed;
  if (!row || !seed) return NO_DRIFT;
  let byConfig = measured.get(seed);
  if (!byConfig) {
    byConfig = new WeakMap();
    measured.set(seed, byConfig);
  }
  const kept = byConfig.get(config);
  if (kept && kept.schema === schema) return kept.view;
  const started = row.state === "started";
  const view: DriftView = {
    changes: started
      ? []
      : settingsChanges(schema, seed.settings, config.settings),
    panes: paneChanges(seed, config).filter(
      (c) =>
        !started ||
        (PANE_OF[c.kind] !== "plando" && PANE_OF[c.kind] !== "locations"),
    ),
    base: seed,
    from: "this seed",
  };
  byConfig.set(config, { schema, view });
  return view;
}

/** The row of the run the caller's scope is, or undefined for Global. */
function useScopeRow() {
  return useRunRow(runOf(useScope()));
}

/** What the scope's draft differs in from its run's seed. */
export function useScopeDrift(): DriftView {
  const row = useScopeRow();

  return useDraft((s) => measure(s.schema, s.config, row));
}

/** Whether the scope's draft differs from its run's seed in anything:
 * a boolean, so a reader redraws when that flips, not on every edit. */
export function useDrifting() {
  const row = useScopeRow();

  return useDraft((s) => {
    const view = measure(s.schema, s.config, row);
    return view.changes.length + view.panes.length > 0;
  });
}

/** The seed drift is measured from, or null for the defaults. */
export const useDriftBase = () => useScopeRow()?.seed ?? null;

/** The seed drift is measured from for run `run`, read in a handler. */
export const driftBaseNow = (run: string | null) =>
  rowIn(useRuns.getState().rows, run)?.seed ?? null;

/** Whether a seed has been built to measure from. */
export function useHasSeed() {
  const id = runOf(useScope());

  return useRuns((s) => rowIn(s.rows, id)?.seed != null);
}

/** Whether resetting `pane` to the defaults or to the seed would change
 * the scope's draft: a boolean, worked out once per draft. */
export function usePaneResets(pane: Pane, to: ResetTo) {
  const seed = useDriftBase();

  const base = to === "seed" ? (seed ?? NO_PANES) : NO_PANES;

  return useDraft((s) => resetChanges(pane, base, s.config));
}

/** Whether a setting of `defs` differs from the seed. */
export function useDriftedIn(defs: SettingDef[]) {
  const row = useScopeRow();

  return useDraft((s) =>
    measure(s.schema, s.config, row).changes.some((c) =>
      defs.some((d) => d.id === c.def.id),
    ),
  );
}

/** No settings: the defaults, as a base that keeps its identity. */
const NONE: Settings = {};

/** The settings drift is measured from, `{}` for the defaults. */
export const useDriftSettings = () => useDriftBase()?.settings ?? NONE;

/** What drift is measured from, for its wording. */
export const useDriftFrom = () =>
  useDriftBase() ? "this seed" : DEFAULTS_FROM;

/** Whether setting `id` differs from the seed: what a change dot marks. */
export function useDrifted(id: string) {
  const row = useScopeRow();

  return useDraft((s) =>
    measure(s.schema, s.config, row).changes.some((c) => c.def.id === id),
  );
}

/** Whether group `name` holds a setting that differs from the seed. */
export function useGroupDrifted(name: string) {
  const row = useScopeRow();

  return useDraft((s) =>
    measure(s.schema, s.config, row).changes.some((c) => c.def.group === name),
  );
}

/** How many settings and pane entries differ from the seed. */
export const useDriftCount = () => {
  const { changes, panes } = useScopeDrift();

  return changes.length + panes.length;
};

/** Which of the colors and music changed in `panes`, in words: "Colors",
 * "Music" or both. */
export function paneWords(panes: PaneChange[]) {
  const kinds = new Set(panes.map((c) => PANE_OF[c.kind]));
  return [kinds.has("colors") && "Colors", kinds.has("audio") && "Music"]
    .filter(Boolean)
    .join(" and ");
}

/** How many checks the scope's draft pins: counted once per place map,
 * not on every draft write. */
export function usePinCount(): number {
  const place = useDraft((s) => s.config.place);

  return useMemo(() => Object.keys(place).length, [place]);
}

/** The groups that hold a setting off its default, as `settings` stood
 * against `schema`, found once per settings map for every group's reader. */
const changedGroups = new WeakMap<
  Settings,
  { schema: SettingDef[]; groups: Set<string> }
>();

function groupsChanged(schema: SettingDef[], settings: Settings) {
  const kept = changedGroups.get(settings);
  if (kept && kept.schema === schema) return kept.groups;
  const groups = new Set(
    schema.filter((d) => isChanged(d, settings)).map((d) => d.group),
  );
  changedGroups.set(settings, { schema, groups });
  return groups;
}

/** Whether group `name` holds a setting off its default in the scope's
 * draft: from the base game, whatever the seed. */
export const useGroupChanged = (name: string) =>
  useDraft((s) => groupsChanged(s.schema, s.config.settings).has(name));
