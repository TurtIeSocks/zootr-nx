import type { RunRow } from "@/bindings";
import { ProgressRing } from "@/components/run-mark";
import { SeedIcons } from "@/components/seed-icons";
import { RequestProvider } from "@/lib/request-provider";
import { PlayButton } from "@/play/play-button";
import type { RunProgress } from "@/playthroughs/progress";
import { lastPlayed, outOf, playedFor } from "@/playthroughs/row-text";

/** Props for {@link ContinueCard}. */
interface ContinueCardProps {
  /** The run played last. */
  row: RunRow;
  /** How far it has got, once known. */
  progress?: RunProgress;
}

/** The run played last, with a large Continue that launches it. Its
 * launch fails under it. */
export function ContinueCard({ row, progress }: ContinueCardProps) {
  const { run, seed } = row;
  const at = lastPlayed(run.played ?? run.started ?? run.created);
  const meta = [
    progress && `${outOf(progress.found, progress.total)} checks`,
    progress?.played === undefined
      ? `Last played ${at}`
      : `${playedFor(progress.played)} played`,
  ].filter(Boolean);
  return (
    <RequestProvider>
      <section
        aria-label="Continue"
        className="flex items-center gap-5 rounded-xl border border-line bg-surface px-6 py-5 shadow-sm"
      >
        {progress && (
          <ProgressRing
            found={progress.found}
            total={progress.total}
            size="lg"
            percent
          />
        )}
        <div className="min-w-0 flex-1">
          <p className="type-overline">Continue · played {at}</p>
          <h2 className="type-display mt-1 truncate">{run.name}</h2>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-ink-muted">
            {seed && <SeedIcons icons={seed.icons} size="sm" />}
            {meta.map((m, i) => (
              <span key={m} className="flex items-center gap-2">
                {i > 0 && <span aria-hidden>·</span>}
                {m}
              </span>
            ))}
          </div>
        </div>
        <PlayButton row={row} label="Continue" />
      </section>
    </RequestProvider>
  );
}
