import { CircleAlert } from "lucide-react";
import type { RunRow } from "@/bindings";
import { Callout } from "@/components/callout";
import { CardHeader } from "@/components/card";
import { FixLink } from "@/components/fix-link";
import { BuildOverview } from "@/play/build-overview";
import { GenerateSteps } from "@/play/generate-steps";
import { useSeeds } from "@/stores/seeds";

/** The Build folder: the steps of the run's seed, and what it builds with.
 * Its seed is made from the run's card. */
export function BuildTab({ row }: { row: RunRow }) {
  return (
    <>
      <CardHeader
        title="New Seed"
        help="seed"
        description="Built from this playthrough's settings, and installed on its target"
      />
      <div className="flex flex-col gap-3 px-4 pt-2 pb-4">
        <GenerateSteps />
        <BuildOverview row={row} />
        <Blocked />
      </div>
    </>
  );
}

/** Why nothing can be installed, while no job runs. */
function Blocked() {
  const [blocked] = useSeeds.usePath("blocked");
  const [busy] = useSeeds.usePath("busy");
  if (!blocked || busy) return null;
  return (
    <Callout tone="gold" icon={CircleAlert}>
      <FixLink why={blocked} />
    </Callout>
  );
}
