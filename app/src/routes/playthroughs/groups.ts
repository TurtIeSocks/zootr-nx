import type { RunRow, RunState } from "@/bindings";
import { STATE_LABELS } from "@/lib/runs";

/** The page's groups, top first. */
const ORDER: RunState[] = ["started", "ready", "new"];

/** One group of the list: a state and its runs. */
export interface RunGroup {
  state: RunState;
  title: string;
  rows: RunRow[];
}

/** The time a run is ordered by: when it was played, else made. */
const at = (r: RunRow) => r.run.played ?? r.run.created;

/** `rows` grouped by state, each newest first: In progress by last played,
 * the others by when they were made. A group with no runs is left out. */
export function groupRuns(rows: RunRow[]): RunGroup[] {
  return ORDER.map((state) => ({
    state,
    title: STATE_LABELS[state],
    rows: rows
      .filter((r) => r.state === state)
      .sort((a, b) =>
        state === "started" ? at(b) - at(a) : b.run.created - a.run.created,
      ),
  })).filter((g) => g.rows.length > 0);
}

/** The run played last, if any has been. */
export function lastPlayedRun(rows: RunRow[]): RunRow | undefined {
  return rows
    .filter((r) => r.run.played)
    .sort((a, b) => (b.run.played ?? 0) - (a.run.played ?? 0))[0];
}
