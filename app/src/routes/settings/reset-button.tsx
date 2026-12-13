import { History, RotateCcw, Shuffle } from "lucide-react";
import type { MouseEvent } from "react";
import type { SettingDef } from "@/bindings";
import { SplitButton, type SplitOption } from "@/components/split-button";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { NO_PANES, type Pane, resetPane } from "@/lib/drift";
import { useRequest } from "@/lib/request";
import { runOf, useScope } from "@/lib/scope";
import { defaults, isChanged, type Patch } from "@/lib/settings";
import { changeDraft, saveDraft, useDraft } from "@/stores/draft";
import {
  driftBaseNow,
  useDriftedIn,
  useHasSeed,
  usePaneResets,
} from "@/stores/scope-drift";
import { type ResetTo, useUi } from "@/stores/ui";

/** One way to reset: what it runs, and whether it would change anything. */
interface Reset {
  run: () => Promise<unknown>;
  changes: boolean;
}

/** How a page's resets read. */
interface ResetWords {
  /** What Reset to Defaults does. */
  defaults: string;
  /** What Reset to This Seed does, given the seed in words. */
  seed: (the: string) => string;
  /** What the page holds, for "Already this seed's …". */
  noun: string;
}

/** Props for {@link ResetSplit}. */
interface ResetSplitProps {
  resets: Record<ResetTo, Reset>;
  words: ResetWords;
}

/** A page back to the defaults or to its seed's, the one used last
 * leading (the defaults while there's no seed) and the other a click away
 * in its menu. The seed is the one drift measures from: a run's own, or the
 * last one built for Global. */
function ResetSplit({ resets, words }: ResetSplitProps) {
  const { run } = useRequest();
  const [lead, setLead] = useUi.usePath("settings.reset");
  const hasSeed = useHasSeed();
  const the = runOf(useScope()) === null ? "the last seed" : "this seed";
  const option = (to: ResetTo, o: Omit<SplitOption, "act">): SplitOption => ({
    ...o,
    act: () => {
      setLead(to);
      run(resets[to].run);
    },
  });
  const options: Record<ResetTo, SplitOption> = {
    defaults: option("defaults", {
      icon: RotateCcw,
      label: "Reset to Defaults",
      line: words.defaults,
      why: !resets.defaults.changes && "Already the defaults",
    }),
    seed: option("seed", {
      icon: History,
      label: `Reset to ${the === "this seed" ? "This" : "Last"} Seed`,
      line: words.seed(the),
      why: hasSeed
        ? !resets.seed.changes && `Already ${the}'s ${words.noun}`
        : "No seed built yet",
    }),
  };
  // With no seed built, resetting to the seed can't act at all, so the
  // defaults lead until there's one.
  const shown: ResetTo = lead === "seed" && !hasSeed ? "defaults" : lead;
  return (
    <SplitButton
      variant="ghost"
      options={Object.values(options)}
      lead={options[shown]}
      more="More ways to reset"
    />
  );
}

/** Props for {@link ResetButton}. */
export interface ResetButtonProps {
  /** The page's settings. */
  defs: SettingDef[];
}

/** A settings page's settings back to their defaults or its seed's. */
export function ResetButton({ defs }: ResetButtonProps) {
  const changed = useDraft((s) =>
    defs.some((d) => isChanged(d, s.config.settings)),
  );
  const run = runOf(useScope());
  const drifted = useDriftedIn(defs);
  const seed = (): Patch => {
    const base = driftBaseNow(run);
    return Object.fromEntries(
      defs.map((d) => [d.id, base?.settings[d.id] as Patch[string]]),
    );
  };
  return (
    <ResetSplit
      resets={{
        defaults: {
          run: () => changeDraft(defaults(defs)),
          changes: changed,
        },
        seed: { run: () => changeDraft(seed()), changes: drifted },
      }}
      words={{
        defaults: "Every setting here back to its default",
        seed: (the) => `Every setting here as ${the} had it`,
        noun: "settings",
      }}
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

/** Props for {@link PaneActions}. */
interface PaneActionsProps extends PaneResetButtonProps {
  /** What Randomize randomizes. */
  tip: string;
  onRandomize: (e: MouseEvent<HTMLButtonElement>) => void;
}

/** A pane's Randomize, held off while its request runs, then its resets. */
export function PaneActions({ pane, tip, onRandomize }: PaneActionsProps) {
  const { busy } = useRequest();
  return (
    <div className="flex flex-wrap gap-2">
      <Tip tip={tip}>
        <Button variant="ghost" disabled={busy} onClick={onRandomize}>
          <Shuffle />
          Randomize
        </Button>
      </Tip>
      <PaneResetButton pane={pane} />
    </div>
  );
}
