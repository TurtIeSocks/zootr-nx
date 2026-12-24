import type { RunRow, SettingDef } from "@/bindings";
import { type Source as Draft, NO_PANES, paneChanges } from "@/lib/drift";
import { count } from "@/lib/format";
import { settingsChanges } from "@/lib/settings";
import { type FullDraft, fullDraft } from "@/stores/draft";

/** How many settings and pane entries `source` sets differently from the
 * base game: what a source's row says it brings. A pane it says nothing
 * about counts as the base game's. */
export function changesFromBase(schema: SettingDef[], source: Draft): number {
  return (
    settingsChanges(schema, {}, source.settings).length +
    paneChanges(NO_PANES, {
      colors: source.colors ?? {},
      audio: source.audio ?? {},
      place: source.place ?? {},
      exclude: source.exclude ?? [],
      season: source.season ?? "vanilla",
      christmas_lights: source.christmas_lights ?? false,
    }).length
  );
}

/** `n` changes in words, "No changes" for none. */
export const changeWords = (n: number) =>
  n === 0 ? "No changes" : count(n, "change");

/** What a run's draft keeps, as a source: its settings and panes. */
export const draftSource = (d: FullDraft): Draft => ({
  settings: d.settings,
  place: d.place,
  exclude: d.exclude,
  colors: d.colors,
  audio: d.audio,
  season: d.season,
  christmas_lights: d.christmas_lights,
});

/** The source run `row` is: its draft as `drafts` last held it, else as
 * the list carried it. */
export const runSource = (row: RunRow, drafts: Record<string, FullDraft>) =>
  draftSource(drafts[row.run.id] ?? fullDraft(row.run.draft));
