import { useEffect } from "react";
import { create } from "zustand";
import { commands, type Progress, type RunRow } from "@/bindings";
import { useChecks } from "@/stores/checks";

/** How far a started run has got, from its save. */
export interface RunProgress {
  found: number;
  total: number;
  /** Time played, in seconds, when the save says. */
  played?: number;
  /** Stones and medallions held, of nine. */
  rewards?: number;
  /** Songs held, of twelve. */
  songs?: number;
}

/** Each run's progress as `run_progress` last read it, by run id, with the
 * row it was read for: a new row (the runs read again, as when a game
 * quits) reads it again. */
interface Read {
  of: RunRow;
  progress: Progress | null;
}

const useRead = create<Record<string, Read>>(() => ({}));

/** The rows whose read is on its way, so a page asking twice asks once. */
const asking = new Set<RunRow>();

/** Reads `row`'s progress from its last save, unless it's read for this
 * row already. A failed read leaves it unknown. */
async function readFor(row: RunRow) {
  if (useRead.getState()[row.run.id]?.of === row || asking.has(row)) return;
  asking.add(row);
  try {
    const read = await commands.runProgress(row.run.id);
    if (read.status === "ok") {
      useRead.setState({ [row.run.id]: { of: row, progress: read.data } });
    }
  } finally {
    asking.delete(row);
  }
}

/** Forgets every read: for tests. */
export const forgetProgress = () => useRead.setState({}, true);

/** The progress of `row`'s run, or undefined while it isn't known or it
 * hasn't started. It's read from the run's last save; the run the tracker
 * follows counts its checks live, ahead of that save. */
export function useRunProgress(row: RunRow): RunProgress | undefined {
  const started = row.state === "started";
  const read = useRead((s) => s[row.run.id]?.progress);
  const [id] = useChecks.usePath("id");
  const [done] = useChecks.usePath("done");
  const [total] = useChecks.usePath("total");
  useEffect(() => {
    if (started) void readFor(row);
  }, [started, row]);
  if (!started) return undefined;
  const live =
    id !== null && id === row.seed?.id ? { found: done, total } : undefined;
  if (!read) return live;
  return {
    found: read.found,
    total: read.total,
    played: read.played ?? undefined,
    rewards: read.rewards,
    songs: read.songs,
    ...live,
  };
}
