import type { RunRow, SettingDef, Summary } from "@/bindings";
import type { FullConfig, Settings } from "@/lib/config";
import { PANE_OF, type PaneChange, paneChanges } from "@/lib/drift";
import { count } from "@/lib/format";
import { runOf, useScope } from "@/lib/scope";
import { type Change, settingsChanges } from "@/lib/settings";
import { useDraft } from "@/stores/draft";
import { useRunRow } from "@/stores/runs";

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

/** The last measure, kept so a page of settings that each ask for it
 * works it out once per change. */
let last:
  | { schema: SettingDef[]; config: FullConfig; seed: Summary; view: DriftView }
  | undefined;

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
  if (last?.schema === schema && last.config === config && last.seed === seed)
    return last.view;
  const started = row.state === "started";
  const view: DriftView = {
    changes: started
      ? []
      : settingsChanges(schema, seed.settings, config.settings),
    panes: paneChanges(seed, config).filter(
      (c) => !started || PANE_OF[c.kind] !== "plando",
    ),
    base: seed,
    from: "this seed",
  };
  last = { schema, config, seed, view };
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

/** The seed drift is measured from, or null for the defaults. */
export const useDriftBase = () => useScopeRow()?.seed ?? null;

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
