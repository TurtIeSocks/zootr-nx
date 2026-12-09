import type { RunRow, RunState, TargetStatus } from "@/bindings";
import { ago } from "@/lib/format";

/** What a run's state is called. */
export const STATE_LABELS: Record<RunState, string> = {
  new: "Not generated yet",
  ready: "Ready to play",
  started: "In progress",
};

/** When a started run was last played, as "played 2h ago". */
export function playedAgo(row: RunRow, now = Date.now()): string | undefined {
  const { played } = row.run;
  return played ? `played ${ago(played * 1000, now)}` : undefined;
}

/** The game version a run builds for: its seed's, else its target's. */
export function versionOf(
  row: RunRow,
  targets: { name: string; release?: string | null }[],
): string | undefined {
  return (
    row.seed?.release ??
    targets.find((t) => t.name === row.run.target)?.release ??
    undefined
  );
}

/** Whether run `row` is the one playing: its target's game runs, and the
 * target's mod stamp is the run's seed in its looks. */
export function isPlaying(
  row: RunRow,
  targets: Pick<TargetStatus, "name" | "running" | "run">[],
): boolean {
  return targets.some(
    (t) => t.name === row.run.target && t.running && t.run === row.run.id,
  );
}
