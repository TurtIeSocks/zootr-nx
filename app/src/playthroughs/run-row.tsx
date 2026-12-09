import { Sparkles } from "lucide-react";
import type { RunRow } from "@/bindings";
import { RunMark } from "@/components/run-mark";
import { SeedIcons } from "@/components/seed-icons";
import { Badge } from "@/components/ui/badge";
import type { RunProgress } from "@/playthroughs/progress";
import { lastPlayed, onDay, outOf } from "@/playthroughs/row-text";
import { RunMenu } from "@/playthroughs/run-menu";
import { go } from "@/stores/shell";

/** Props for {@link PlaythroughRow}. */
interface PlaythroughRowProps {
  row: RunRow;
  /** How far a started run has got, once known. */
  progress?: RunProgress;
  /** Names the run's target: the runs use more than one. */
  showTarget: boolean;
}

/** The right column: when, with a second line under it. */
function When({
  row,
  progress,
}: Pick<PlaythroughRowProps, "row" | "progress">) {
  const { run, seed, state } = row;
  const [first, second] =
    state === "started"
      ? [
          lastPlayed(run.played ?? run.started ?? run.created),
          progress && outOf(progress.found, progress.total),
        ]
      : state === "ready"
        ? [`Generated ${onDay(seed?.time ?? run.created)}`, "Not played yet"]
        : [`Created ${onDay(run.created)}`, undefined];
  return (
    <span className="text-right text-[12.5px] text-ink-muted">
      {first}
      {second && (
        <small className="block text-[11.5px] text-ink-faint">{second}</small>
      )}
    </span>
  );
}

/** One playthrough as a row: a click opens it on Play. */
export function PlaythroughRow({
  row,
  progress,
  showTarget,
}: PlaythroughRowProps) {
  const { run, seed, state } = row;
  const note = run.note?.split("\n")[0]?.trim();
  return (
    <article className="group relative rounded-md transition-colors duration-(--duration-fast) hover:bg-surface-hover">
      <button
        type="button"
        onClick={() => go({ tab: "Play", run: run.id })}
        className="grid min-h-16 w-full cursor-pointer grid-cols-[36px_minmax(0,1fr)_132px_150px] items-center gap-4 rounded-md py-2.5 pr-14 pl-3 text-left"
      >
        <RunMark
          state={state}
          progress={
            progress && { found: progress.found, total: progress.total }
          }
        />
        <div className="min-w-0">
          <h2 className="flex items-center gap-2 font-semibold text-sm leading-5">
            <span className="truncate">{run.name}</span>
            {run.kind.type === "ap" && <Badge variant="ap">Archipelago</Badge>}
            {showTarget && (
              <span className="shrink-0 font-normal text-ink-faint text-xs">
                {run.target}
              </span>
            )}
          </h2>
          <p
            className={
              note
                ? "mt-px truncate text-[12.5px] text-ink-muted leading-[17px]"
                : "mt-px truncate text-[12.5px] text-ink-faint leading-[17px]"
            }
          >
            {note || "From your defaults"}
          </p>
        </div>
        {seed ? (
          <SeedIcons icons={seed.icons} size="sm" />
        ) : (
          <span className="inline-flex items-center gap-1 font-medium text-[12.5px] text-primary-ink">
            <Sparkles className="size-3.5" />
            Generate
          </span>
        )}
        <When row={row} progress={progress} />
      </button>
      <RunMenu
        row={row}
        className="absolute top-1/2 right-3 -translate-y-1/2 opacity-0 transition-opacity duration-(--duration-fast) focus-visible:opacity-100 group-focus-within:opacity-100 group-hover:opacity-100 data-[state=open]:opacity-100"
      />
    </article>
  );
}
