import { lastStep } from "@/lib/map/steps";
import { useBench } from "@/stores/bench";
import { useChecks } from "@/stores/checks";

/** How many steps the slider has: every round the bench numbers, or with
 * Hero only each round that holds a hero check. */
export function useLastStep(): number {
  const rows = useChecks((s) => s.rows);
  const rounds = useBench((s) => s.rounds);
  const hero = useBench((s) => s.hero);

  return lastStep(rows, rounds, hero);
}
