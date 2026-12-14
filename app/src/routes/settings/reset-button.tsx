import type { SettingDef } from "@/bindings";
import { runOf, useScope } from "@/lib/scope";
import { defaults, isChanged, type Patch } from "@/lib/settings";
import { ResetSplit } from "@/routes/settings/shared/reset-split";
import { changeDraft, useDraft } from "@/stores/draft";
import { driftBaseNow, useDriftedIn } from "@/stores/scope-drift";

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
