import type { SettingDef } from "@/bindings";
import { useRun } from "@/lib/request";
import {
  allPatch,
  nonePatch,
  type Section,
  wouldAll,
  wouldNone,
} from "@/lib/section";
import { type ConfigState, useConfig } from "@/stores/config";
import { changeDraft, draftNow, useDraft } from "@/stores/draft";
import { useUi } from "@/stores/ui";

/** What All and None do over a section's settings: whether each would
 * change any, kept up to date, and the change itself, read at the click. */
export function useAllNone(defs: SettingDef[]) {
  const picks = useUi((s) => s.settings.picks);

  const run = useRun();

  const section = (s: ConfigState): Section => ({
    defs,
    schema: s.schema,
    settings: s.config.settings,
    picks,
  });

  const all = useDraft((s) => wouldAll(section(s)));
  const none = useDraft((s) => wouldNone(section(s)));

  const patch = (on: boolean) =>
    (on ? allPatch : nonePatch)({
      defs,
      schema: useConfig.getState().schema,
      settings: draftNow().settings,
      picks: useUi.getState().settings.picks,
    });

  return {
    would: (on: boolean) => (on ? all : none),
    onPick: (on: boolean) => run(() => changeDraft(patch(on))),
  };
}

/** What All or None says when it would change nothing. */
export const already = (on: boolean) =>
  on
    ? "Nothing here is left to turn on"
    : "Everything here is already off or at its default";

/** What All and None do to a section's rows. */
export const tip = (on: boolean) =>
  on
    ? "Turns on everything here, with your last picks or ours. Again, it swaps the two"
    : "Turns off every toggle here and puts the rest back to default";
