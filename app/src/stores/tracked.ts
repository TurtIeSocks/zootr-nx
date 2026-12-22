import { commands, type RunRow, type SeedSource } from "@/bindings";
import { isPlaying } from "@/lib/runs";
import { useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";

/** The run the tracker views load: the one open, or null outside a run,
 * which the backend takes as the run playing, else the run played last. */
export const trackedRun = () => useRoute.getState().run;

/** Whether the Dev map shows, which loads the bench seed in place of the
 * open run's. */
const benching = () => useRoute.getState().tab === "DevMap";

/** Whether an agent's run is open, which shows its last save alone: no
 * event of the run playing is for it. */
export const bootOpen = () => useRoute.getState().boot !== null;

/** Whether the tracker views only show, and draw no control that writes:
 * an agent's run is open. */
export const useReadOnly = () => useRoute((s) => s.boot !== null);

/** What is open as the backend's seed source: an agent's run, or
 * {@link trackedRun}. */
export function openSource(): SeedSource {
  const { run, boot } = useRoute.getState();
  if (boot !== null) return { Boot: boot };
  return run === null ? "Installed" : { Run: run };
}

/** {@link openSource}, or the bench seed while the Dev map shows. */
export const trackedSource = (): SeedSource =>
  benching() ? "Bench" : openSource();

/** Whether run `id` is the one playing, by the targets' status. */
export function playingNow(id: string | null): boolean {
  const { targets } = useSeeds.getState().status;
  if (id === null) return targets.some((t) => t.running && !!t.run);
  const row = useRuns.getState().rows.find((r) => r.run.id === id);
  return !!row && isPlaying(row, targets);
}

/** Whether the run open (outside a run, any run) is playing now, kept in
 * step with the targets' status. An agent's run never is. Subscribes to the answer alone, so the
 * rows and targets churning leave the caller as it was. */
export function usePlayingNow(): boolean {
  const run = useRoute((s) => s.run);
  const boot = useRoute((s) => s.boot);
  const target = useRuns(
    (s) => s.rows.find((r) => r.run.id === run)?.run.target,
  );

  return useSeeds((s) =>
    run === null
      ? boot === null && s.status.targets.some((t) => t.running && !!t.run)
      : target !== undefined &&
        s.status.targets.some(
          (t) => t.name === target && t.running && t.run === run,
        ),
  );
}

/** What the tracker views load for, as one string: the run, its seed, and
 * whether it plays, or the bench. Outside a run, the run playing. */
function key(): string {
  const run = trackedRun();
  const row = useRuns.getState().rows.find((r) => r.run.id === run);
  const playing = useSeeds
    .getState()
    .status.targets.find((t) => t.running && t.run)?.run;
  return JSON.stringify([
    run,
    useRoute.getState().boot,
    row?.run.seed ?? null,
    playingNow(run),
    playing,
    benching(),
  ]);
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
export const usePlaying = usePlayingNow;

/** Whether `row`'s run is the one playing, by the targets' status. */
export function usePlayingRun(row: RunRow): boolean {
  return useSeeds((s) => isPlaying(row, s.status.targets));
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
