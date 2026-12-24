import type {
  AudioDraft,
  Pick as ColorPick,
  Pool,
  PoolMode,
  SeasonPick,
  Summary,
} from "@/bindings";
import { same } from "@/lib/api";
import { tidy } from "@/lib/audio";
import type { FullConfig, Settings } from "@/lib/config";
import { LIGHTS } from "@/lib/lights";
import type { Change } from "@/lib/saved-sets";
import { SEASON } from "@/lib/season";

/** The panes beside the settings whose drafts drift counts. */
export type Pane = "colors" | "audio" | "plando" | "locations";

/** What the panes' drafts are measured from: a seed's, as asked. */
export type PaneBase = Pick<
  Summary,
  "colors" | "audio" | "place" | "exclude" | "season" | "christmas_lights"
>;

/** The panes with nothing set: what the defaults are. */
export const NO_PANES: PaneBase = {
  colors: {},
  audio: {},
  place: {},
  exclude: [],
  season: "vanilla",
  christmas_lights: false,
};

/** A draft a source keeps — a seed's or a favorite's. A pane it says nothing
 * about is absent, and stays exactly as it is. */
export type Draft = {
  colors?: PaneBase["colors"] | null;
  audio?: PaneBase["audio"] | null;
  place?: PaneBase["place"] | null;
  exclude?: PaneBase["exclude"] | null;
  season?: PaneBase["season"] | null;
  christmas_lights?: PaneBase["christmas_lights"] | null;
};

/** A draft with its settings: what a History row or a favorite row keeps. */
export type Source = Draft & { settings: Settings };

/** `base`'s panes, with each one it says nothing about taken from `c`: it
 * then counts as matching, and resets to itself. */
export const named = (base: Draft, c: FullConfig): PaneBase => ({
  colors: base.colors ?? c.colors,
  audio: base.audio ?? c.audio,
  place: base.place ?? c.place,
  exclude: base.exclude ?? c.exclude,
  season: base.season ?? c.season,
  christmas_lights: base.christmas_lights ?? c.christmas_lights,
});

/** One pane entry that differs from the base: a palette, the season, the
 * Christmas lights, a pool, a track override or a pin, as it was and is. Unset is undefined. */
export type PaneChange =
  | { kind: "palette"; key: string; before?: ColorPick; after?: ColorPick }
  | { kind: "season"; key: string; before?: SeasonPick; after?: SeasonPick }
  | { kind: "lights"; key: string; before?: boolean; after?: boolean }
  | { kind: "pool"; key: Pool; before?: PoolMode; after?: PoolMode }
  | { kind: "track"; key: string; before?: string; after?: string }
  | { kind: "pin"; key: string; before?: string; after?: string }
  | { kind: "excluded"; key: string; before?: string; after?: string };

/** The pane each kind of change is on. */
export const PANE_OF: Record<PaneChange["kind"], Pane> = {
  palette: "colors",
  season: "colors",
  lights: "colors",
  pool: "audio",
  track: "audio",
  pin: "plando",
  excluded: "locations",
};

/** `rec` without the entries that say what an unset one means. */
const unset = <T>(rec: Record<string, T> | undefined, value: T) =>
  Object.fromEntries(Object.entries(rec ?? {}).filter(([, v]) => v !== value));

/** Each key whose value differs between `a` and `b`, sorted, with both. */
function differ<T>(a: Record<string, T>, b: Record<string, T>) {
  const keys = [...new Set([...Object.keys(a), ...Object.keys(b)])].sort();
  return keys
    .filter((k) => !same(a[k], b[k]))
    .map((key) => ({ key, before: a[key], after: b[key] }));
}

/** A name list as the record {@link differ} compares: each name to a
 * mark, so a name only one side lists shows as added or dropped. */
const listed = (names: string[]) =>
  Object.fromEntries(names.map((n) => [n, "excluded"]));

/** Every palette, season, light, pool, track and pin `config` sets differently from
 * `base`. Vanilla palettes and pools count as unset, as the backend reads
 * them. */
export function paneChanges(
  base: PaneBase,
  config: Pick<FullConfig, keyof PaneBase>,
): PaneChange[] {
  const pools = (d: AudioDraft) => unset(d.pools, "vanilla" as PoolMode);
  return [
    ...differ(
      unset(base.colors, "vanilla" as ColorPick),
      unset(config.colors, "vanilla" as ColorPick),
    ).map((c) => ({ kind: "palette" as const, ...c })),
    ...differ({ [SEASON]: base.season }, { [SEASON]: config.season }).map(
      (c) => ({ kind: "season" as const, ...c }),
    ),
    ...differ(
      { [LIGHTS]: base.christmas_lights },
      { [LIGHTS]: config.christmas_lights },
    ).map((c) => ({ kind: "lights" as const, ...c })),
    ...differ(pools(base.audio), pools(config.audio)).map((c) => ({
      kind: "pool" as const,
      ...c,
      key: c.key as Pool,
    })),
    ...differ(base.audio.tracks ?? {}, config.audio.tracks ?? {}).map((c) => ({
      kind: "track" as const,
      ...c,
    })),
    ...differ(base.place, config.place).map((c) => ({
      kind: "pin" as const,
      ...c,
    })),
    ...differ(listed(base.exclude), listed(config.exclude)).map((c) => ({
      kind: "excluded" as const,
      ...c,
    })),
  ];
}

/** Pane `pane`'s draft back to `base`'s. A locked palette keeps its pick,
 * and a locked season or lights their own: locks hold against every reset. */
export function resetPane(pane: Pane, base: PaneBase): Change {
  switch (pane) {
    case "colors":
      return (c) => {
        const colors = { ...base.colors };
        for (const id of c.color_locks) {
          if (c.colors[id] === undefined) delete colors[id];
          else colors[id] = c.colors[id];
        }
        return {
          colors: unset(colors, "vanilla" as ColorPick),
          season: c.color_locks.includes(SEASON) ? c.season : base.season,
          christmas_lights: c.color_locks.includes(LIGHTS)
            ? c.christmas_lights
            : base.christmas_lights,
        };
      };
    case "audio":
      return () => ({ audio: tidy(base.audio) });
    case "plando":
      return () => ({ place: { ...base.place } });
    case "locations":
      return () => ({ exclude: [...base.exclude] });
  }
}

/** Whether `change` would change anything in `config`. */
export const changesAnything = (change: Change, config: FullConfig) =>
  Object.entries(change(config)).some(
    ([k, v]) =>
      !same(
        normal(v),
        normal(config[k as keyof FullConfig] as Record<string, unknown>),
      ),
  );

/** What resetting each pane to a base would do to a config, by base and
 * then config: worked out once per change, not by every reader on every
 * write. */
const resets = new WeakMap<
  PaneBase,
  WeakMap<FullConfig, Partial<Record<Pane, boolean>>>
>();

/** Whether resetting `pane` to `base` would change anything in `config`,
 * kept for the pair so every reader of it asks once. */
export function resetChanges(pane: Pane, base: PaneBase, config: FullConfig) {
  let byConfig = resets.get(base);
  if (!byConfig) {
    byConfig = new WeakMap();
    resets.set(base, byConfig);
  }
  let panes = byConfig.get(config);
  if (!panes) {
    panes = {};
    byConfig.set(config, panes);
  }
  const kept = panes[pane];
  if (kept !== undefined) return kept;
  const changes = changesAnything(resetPane(pane, base), config);
  panes[pane] = changes;
  return changes;
}

/** `rec` with its keys sorted, so two holding the same compare the same. */
const normal = (rec: unknown) =>
  rec && typeof rec === "object" && !Array.isArray(rec)
    ? Object.fromEntries(
        Object.entries(rec).sort(([a], [b]) => (a < b ? -1 : 1)),
      )
    : rec;
