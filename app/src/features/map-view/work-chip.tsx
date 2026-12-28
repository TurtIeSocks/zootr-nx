import { Spinner } from "@/components/load-gate";
import { GLASS } from "@/features/map-view/glass";
import { useNow } from "@/lib/use-now";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** How long work goes on before the map says so, in ms: quick work would
 * only flash. */
const QUIET = 400;

/** What the map's backend is busy with, and for how long: the oldest of
 * it. */
export function WorkChip() {
  const work = useShell((s) => s.pages?.working?.[0]);

  const now = useNow(work !== undefined);

  if (!work || now - work.since < QUIET) return null;

  const secs = Math.floor((now - work.since) / 1000);

  return (
    <p
      role="status"
      className={cn(
        GLASS,
        "flex items-center gap-2 whitespace-nowrap rounded-full px-4 py-2 font-medium text-sm",
      )}
    >
      <Spinner className="text-primary-ink" />
      {work.what}…
      <span aria-hidden className="text-ink-muted tabular-nums">
        {secs} s
      </span>
    </p>
  );
}
