import { useEffect } from "react";
import { create } from "zustand";
import { commands, type Progress, type RunRow } from "@/bindings";
import { isPlaying } from "@/lib/runs";
import { useChecks } from "@/stores/checks";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";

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

/** Reads `row`'s progress again, as after its save was restored. */
export function rereadProgress(row: RunRow) {
  const { [row.run.id]: _, ...rest } = useRead.getState();
  useRead.setState(rest, true);
  void readFor(row);
}

/** Reads `row`'s progress from its save once it has started. */
function useProgressRead(row: RunRow) {
  const started = row.state === "started";

  useEffect(() => {
    if (started) void readFor(row);
  }, [started, row]);
}

/** Whether the tracker follows `row`'s run: the run open, or on Home the
 * run playing. */
function useFollowing(row: RunRow): boolean {
  const open = useRoute((s) => s.run);
  const playing = useSeeds((s) => isPlaying(row, s.status.targets));

  return open === row.run.id || (open === null && playing);
}

/** The tracker's checks found, when it follows `row`'s run and has read its
 * checks, else -1. A row it isn't following reads -1, so a found check
 * redraws the followed row only, not every row of the list. */
function useLiveFound(row: RunRow): number {
  const following = useFollowing(row);

  const seed = row.seed?.id;

  return useChecks((s) =>
    following && seed !== undefined && s.id === seed && s.total > 0
      ? s.done
      : -1,
  );
}

/** The tracker's checks in all, as {@link useLiveFound}, else 0. */
function useLiveTotal(row: RunRow): number {
  const following = useFollowing(row);

  const seed = row.seed?.id;

  return useChecks((s) =>
    following && seed !== undefined && s.id === seed ? s.total : 0,
  );
}

/** Checks `row`'s run has found, or undefined while it isn't known or it
 * hasn't started. It's read from the run's last save. The run the tracker
 * follows counts its checks live, ahead of that save. A tracker left on
 * the run's seed with nothing read never stands in for the save. */
export function useRunFound(row: RunRow): number | undefined {
  const read = useRead((s) => s[row.run.id]?.progress?.found);
  const live = useLiveFound(row);
  useProgressRead(row);

  if (row.state !== "started") return undefined;

  return live >= 0 ? live : read;
}

/** Checks `row`'s run has in all, known as {@link useRunFound}. */
export function useRunTotal(row: RunRow): number | undefined {
  const read = useRead((s) => s[row.run.id]?.progress?.total);
  const live = useLiveTotal(row);
  useProgressRead(row);

  if (row.state !== "started") return undefined;

  return live > 0 ? live : read;
}

/** Time `row`'s run has played, in seconds, when its save says. */
export function useRunPlayed(row: RunRow): number | undefined {
  const read = useRead((s) => s[row.run.id]?.progress?.played);
  useProgressRead(row);

  if (row.state !== "started") return undefined;

  return read ?? undefined;
}

/** Stones and medallions `row`'s run holds, of nine, when its save says. */
export function useRunRewards(row: RunRow): number | undefined {
  const read = useRead((s) => s[row.run.id]?.progress?.rewards);
  useProgressRead(row);

  if (row.state !== "started") return undefined;

  return read;
}

/** Songs `row`'s run holds, of thirteen, when its save says. */
export function useRunSongs(row: RunRow): number | undefined {
  const read = useRead((s) => s[row.run.id]?.progress?.songs);
  useProgressRead(row);

  if (row.state !== "started") return undefined;

  return read;
}
