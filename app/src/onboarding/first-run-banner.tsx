import { Sparkles } from "lucide-react";
import { Callout } from "@/components/callout";
import { useRoute } from "@/stores/route";
import { useRunRow } from "@/stores/runs";
import { useSetup } from "@/stores/setup";

/** Tells the player what to do on the Randomizer pages of the playthrough
 * the first-launch stepper made. It closes on its own once the run has a
 * seed. */
export function FirstRunBanner() {
  const [run] = useRoute.usePath("run");
  const [first] = useSetup.usePath("firstRun");
  const row = useRunRow(run);
  if (run === null || run !== first || row?.state !== "new") return null;
  return (
    <Callout tone="info" icon={Sparkles}>
      Choose your settings, then go to Play and Generate. Every setting starts
      from the Global defaults.
    </Callout>
  );
}
