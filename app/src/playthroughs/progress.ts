import type { RunRow } from "@/bindings";
import { useChecks } from "@/stores/checks";

/** How far a started run has got, from its save. */
export interface RunProgress {
  found: number;
  total: number;
  /** Time played, in seconds, when the save says. */
  played?: number;
}

/** The progress of `row`'s run, or undefined while it isn't known. Until
 * every run's save is read, only the run the tracker follows has any. */
export function useRunProgress(row: RunRow): RunProgress | undefined {
  const [id] = useChecks.usePath("id");
  const [found] = useChecks.usePath("done");
  const [total] = useChecks.usePath("total");
  if (row.state !== "started" || id === null || id !== row.seed?.id)
    return undefined;
  return { found, total };
}
