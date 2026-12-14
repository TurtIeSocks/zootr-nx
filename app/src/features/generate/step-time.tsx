import { seconds } from "@/features/generate/seconds";
import { useNow } from "@/features/generate/use-now";
import type { StepRow } from "@/stores/seeds";

/** Props for {@link StepTime}. */
interface StepTimeProps {
  row: StepRow;
  /** It's the step running now: its clock is live. */
  ticking: boolean;
  /** The run failed in this step, which stopped its clock. */
  failed: boolean;
}

/** A step's time: its live clock while it runs, its seconds once ended,
 * and none for a step the run failed or stopped in. Redraws with the
 * clock. */
export function StepTime({ row, ticking, failed }: StepTimeProps) {
  const now = useNow(ticking);

  const secs = ticking ? (now - row.started) / 1000 : failed ? null : row.secs;

  if (secs === null) return null;

  return (
    <span className="ml-auto font-mono text-ink-muted">{seconds(secs)}</span>
  );
}
