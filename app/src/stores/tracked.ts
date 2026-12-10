import { commands, type RunRow } from "@/bindings";
import { isPlaying } from "@/lib/runs";
import { useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";

/** The run the tracker views load: the one open, or null outside a run,
 * which the backend takes as the run playing, else the run played last. */
export const trackedRun = () => useRoute.getState().run;

/** Whether run `id` is the one playing, by the targets' status. */
export function playingNow(id: string | null): boolean {
  const { targets } = useSeeds.getState().status;
  if (id === null) return targets.some((t) => t.running && !!t.run);
  const row = useRuns.getState().rows.find((r) => r.run.id === id);
  return !!row && isPlaying(row, targets);
}

/** Whether the run open (outside a run, any run) is playing now, kept in
 * step with the targets' status. */
export function usePlayingNow(): boolean {
  useSeeds((s) => s.status.targets);
  useRuns((s) => s.rows);
  return playingNow(useRoute((s) => s.run));
}

/** What the tracker views load for, as one string: the run, its seed, and
 * whether it plays. Outside a run, the run playing. */
function key(): string {
  const run = trackedRun();
  const row = useRuns.getState().rows.find((r) => r.run.id === run);
  const playing = useSeeds
    .getState()
    .status.targets.find((t) => t.running && t.run)?.run;
  return JSON.stringify([run, row?.run.seed ?? null, playingNow(run), playing]);
}

/** Calls `load` each time the run the tracker views load for changes, its
 * seed does, or it starts or stops playing. Returns what stops it. */
export function onTracked(load: () => void): () => void {
  let last = key();
  const check = () => {
    const now = key();
    if (now === last) return;
    last = now;
    load();
  };
  const stops = [
    useRoute.subscribe(check),
    useRuns.subscribe(check),
    useSeeds.subscribe(check),
  ];
  return () => {
    for (const stop of stops) stop();
  };
}

/** The open run's seed's History id, once it has one. */
export function useRunSeed(): number | undefined {
  const run = useRoute((s) => s.run);
  const seed = useRuns((s) => s.rows.find((r) => r.run.id === run)?.run.seed);
  return seed ? Number(seed) : undefined;
}

/** Whether the run open is the one playing. Outside a run, whether any
 * run plays. */
export function usePlaying(): boolean {
  const run = useRoute((s) => s.run);
  const row = useRuns((s) => s.rows.find((r) => r.run.id === run));
  const targets = useSeeds((s) => s.status.targets);
  if (run === null) return targets.some((t) => t.running && !!t.run);
  return !!row && isPlaying(row, targets);
}

/** Whether `row`'s run is the one playing, by the targets' status. */
export function usePlayingRun(row: RunRow): boolean {
  const targets = useSeeds((s) => s.status.targets);
  return isPlaying(row, targets);
}

/** Whether {@link followOpenRun} has started. */
let following = false;

/** Tells the live watch which run the main window has open, now and each
 * time that changes, so it follows that run's target. Once per window. */
export function followOpenRun() {
  if (following) return;
  following = true;
  let last = trackedRun();
  void commands.liveFollow(last);
  useRoute.subscribe((s) => {
    if (s.run === last) return;
    last = s.run;
    void commands.liveFollow(last);
  });
}
