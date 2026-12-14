import type { RunRow } from "@/bindings";
import { ProgressRing } from "@/components/run-mark";
import { SeedIcons } from "@/components/seed-icons";
import { PlayButton } from "@/features/generate";
import {
  lastPlayed,
  outOf,
  playedFor,
  useRunFound,
  useRunPlayed,
  useRunTotal,
} from "@/features/runs";
import { RequestProvider } from "@/lib/request-provider";
import { go } from "@/stores/shell";

/** Props for {@link ContinueCard}. */
interface ContinueCardProps {
  /** The run played last. */
  row: RunRow;
}

/** The run played last, with a large Continue that launches it. Its
 * launch fails under it. A click anywhere else opens it on Play. */
export function ContinueCard({ row }: ContinueCardProps) {
  const { run, seed } = row;
  const at = lastPlayed(run.played ?? run.started ?? run.created);

  return (
    <RequestProvider>
      <section
        aria-label="Continue"
        className="relative flex items-center gap-5 rounded-xl border border-line bg-surface px-6 py-5 shadow-sm transition-colors duration-(--duration-fast) hover:bg-surface-hover"
      >
        {/* Beside Continue, not around it, so its click stays its own. */}
        <button
          type="button"
          aria-label={`Open ${run.name}`}
          onClick={() => go({ tab: "Play", run: run.id })}
          className="absolute inset-0 cursor-pointer rounded-xl"
        />
        <ContinueRing row={row} />
        <div className="min-w-0 flex-1">
          <p className="type-overline">Continue · played {at}</p>
          <h2 className="type-display mt-1 truncate">{run.name}</h2>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-ink-muted">
            {seed && <SeedIcons icons={seed.icons} size="sm" />}
            <ContinueMeta row={row} at={at} />
          </div>
        </div>
        <div className="relative">
          <PlayButton row={row} label="Continue" />
        </div>
      </section>
    </RequestProvider>
  );
}

/** The ring of checks found, once known. Subscribes to the checks found and
 * in all. */
function ContinueRing({ row }: { row: RunRow }) {
  const found = useRunFound(row);
  const total = useRunTotal(row);

  if (found === undefined || total === undefined) return null;

  return <ProgressRing found={found} total={total} percent />;
}

/** The run's facts: checks found and time played, or when it was last
 * played. Subscribes to the checks and the time played. */
function ContinueMeta({ row, at }: { row: RunRow; at: string }) {
  const found = useRunFound(row);
  const total = useRunTotal(row);
  const played = useRunPlayed(row);

  const meta = [
    found !== undefined && total !== undefined
      ? `${outOf(found, total)} checks`
      : undefined,
    played === undefined ? `Last played ${at}` : `${playedFor(played)} played`,
  ].filter((m) => m !== undefined);

  return meta.map((m, i) => (
    <span key={m} className="flex items-center gap-2">
      {i > 0 && <span aria-hidden>·</span>}
      {m}
    </span>
  ));
}
