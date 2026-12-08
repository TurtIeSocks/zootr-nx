import type { RunRow, RunState, Summary, TargetStatus } from "@/bindings";
import { ago } from "@/lib/format";

/** What a run's state is called. */
export const STATE_LABELS: Record<RunState, string> = {
  new: "New",
  ready: "Ready",
  started: "Started",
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

/** Whether run `row`'s game is running: its target runs, with its seed
 * installed on it. */
export function isPlaying(
  row: RunRow,
  targets: Pick<TargetStatus, "name" | "running">[],
  installed: Pick<Summary, "id"> | null,
): boolean {
  return (
    row.state === "started" &&
    !!row.seed &&
    installed?.id === row.seed.id &&
    targets.some((t) => t.name === row.run.target && t.running)
  );
}
