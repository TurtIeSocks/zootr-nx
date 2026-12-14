import { Sparkles } from "lucide-react";
import { memo } from "react";
import type { RunRow } from "@/bindings";
import { SeedIcons } from "@/components/seed-icons";
import { Badge } from "@/components/ui/badge";
import {
  lastPlayed,
  onDay,
  outOf,
  RunMenu,
  RunProgressMark,
  useRunFound,
  useRunTotal,
} from "@/features/runs";
import { useRunRow } from "@/stores/runs";
import { go } from "@/stores/shell";

/** Props for {@link PlaythroughRow}. */
interface PlaythroughRowProps {
  /** The run's id: the row follows its run alone. */
  id: string;
  /** Names the run's target: the runs use more than one. */
  showTarget: boolean;
}

/** One playthrough as a row: a click opens it on Play. Subscribes to its own
 * run, so a change to another run leaves it undrawn. */
export const PlaythroughRow = memo(function PlaythroughRow({
  id,
  showTarget,
}: PlaythroughRowProps) {
  const row = useRunRow(id);

  if (!row) return null;

  return <RowArticle row={row} showTarget={showTarget} />;
});

/** Props for {@link RowArticle}. */
interface RowArticleProps {
  row: RunRow;
  showTarget: boolean;
}

/** The row's article, for the run it follows. */
function RowArticle({ row, showTarget }: RowArticleProps) {
  const { run, seed, state } = row;
  const note = run.note?.split("\n")[0]?.trim();
  const [first, second] =
    state === "started"
      ? [lastPlayed(run.played ?? run.started ?? run.created), undefined]
      : state === "ready"
        ? [`Generated ${onDay(seed?.time ?? run.created)}`, "Not played yet"]
        : [`Created ${onDay(run.created)}`, undefined];

  return (
    <article className="group relative rounded-md transition-colors duration-(--duration-fast) hover:bg-surface-hover">
      <button
        type="button"
        onClick={() => go({ tab: "Play", run: run.id })}
        className="grid min-h-16 w-full cursor-pointer grid-cols-[36px_minmax(0,1fr)_132px_150px] items-center gap-4 rounded-md py-2.5 pr-14 pl-3 text-left"
      >
        <RunProgressMark row={row} />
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
        <span className="text-right text-[12.5px] text-ink-muted">
          {first}
          {state === "started" ? (
            <Found row={row} />
          ) : (
            second && (
              <small className="block text-[11.5px] text-ink-faint">
                {second}
              </small>
            )
          )}
        </span>
      </button>
      <RunMenu
        row={row}
        className="absolute inset-y-0 right-3 my-auto opacity-0 transition-opacity duration-(--duration-fast) focus-visible:opacity-100 group-focus-within:opacity-100 group-hover:opacity-100 data-[state=open]:opacity-100"
      />
    </article>
  );
}

/** How many checks a started run has found of all, once known. Subscribes to
 * both counts. */
function Found({ row }: { row: RunRow }) {
  const found = useRunFound(row);
  const total = useRunTotal(row);

  if (found === undefined || total === undefined) return null;

  return (
    <small className="block text-[11.5px] text-ink-faint">
      {outOf(found, total)}
    </small>
  );
}
