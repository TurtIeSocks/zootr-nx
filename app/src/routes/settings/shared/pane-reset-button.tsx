import { NO_PANES, type Pane, resetPane } from "@/lib/drift";
import { runOf, useScope } from "@/lib/scope";
import { ResetSplit } from "@/routes/settings/shared/reset-split";
import type { Reset, ResetWords } from "@/routes/settings/shared/reset-types";
import { saveDraft } from "@/stores/draft";
import { driftBaseNow, usePaneResets } from "@/stores/scope-drift";
import type { ResetTo } from "@/stores/ui";

/** Props for {@link PaneResetButton}. */
interface PaneResetButtonProps {
  pane: Pane;
}

/** A pane's draft back to none set or to its seed's. Locked palettes
 * keep their picks. */
export function PaneResetButton({ pane }: PaneResetButtonProps) {
  const run = runOf(useScope());

  const defaults = usePaneResets(pane, "defaults");
  const seed = usePaneResets(pane, "seed");

  const reset = (to: ResetTo, changes: boolean): Reset => ({
    run: () =>
      saveDraft(
        resetPane(
          pane,
          to === "seed" ? (driftBaseNow(run) ?? NO_PANES) : NO_PANES,
        ),
      ),
    changes,
  });

  return (
    <ResetSplit
      resets={{
        defaults: reset("defaults", defaults),
        seed: reset("seed", seed),
      }}
      words={PANE_WORDS[pane]}
    />
  );
}

/** How each pane's resets read. */
const PANE_WORDS: Record<Pane, ResetWords> = {
  colors: {
    defaults: "Every unlocked palette back to Vanilla",
    seed: (the) => `Every unlocked palette as ${the} had it`,
    noun: "colors",
  },
  audio: {
    defaults: "Every pool and track back to vanilla",
    seed: (the) => `Every pool and track as ${the} had it`,
    noun: "music",
  },
  plando: {
    defaults: "Every pin taken off, so every check shuffles",
    seed: (the) => `The pins ${the} had`,
    noun: "pins",
  },
  locations: {
    defaults: "Every check back in the shuffle",
    seed: (the) => `The exclusion list ${the} had`,
    noun: "exclusions",
  },
};
