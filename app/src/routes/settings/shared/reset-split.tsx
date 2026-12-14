import { History, RotateCcw } from "lucide-react";
import { SplitButton, type SplitOption } from "@/components/split-button";
import { useRequest } from "@/lib/request";
import { runOf, useScope } from "@/lib/scope";
import type { Reset, ResetWords } from "@/routes/settings/shared/reset-types";
import { useHasSeed } from "@/stores/scope-drift";
import { type ResetTo, useUi } from "@/stores/ui";

/** Props for {@link ResetSplit}. */
interface ResetSplitProps {
  resets: Record<ResetTo, Reset>;
  words: ResetWords;
}

/** A page back to the defaults or to its seed's, the one used last
 * leading (the defaults while there's no seed) and the other a click away
 * in its menu. The seed is the one drift measures from: a run's own, or the
 * last one built for Global. */
export function ResetSplit({ resets, words }: ResetSplitProps) {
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
