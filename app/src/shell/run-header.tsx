import { ArrowLeft } from "lucide-react";
import type { RunRow } from "@/bindings";
import { RunMark } from "@/components/run-mark";
import { isPlaying, playedAgo, STATE_LABELS, versionOf } from "@/lib/runs";
import { cn } from "@/lib/utils";
import { Ping } from "@/shell/status-pill";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { go } from "@/stores/shell";

/** A pulsing dot while the run's game plays. */
function PlayingDot() {
  return (
    <span
      role="img"
      aria-label="playing"
      className="relative size-2 shrink-0 rounded-full bg-primary"
    >
      <Ping className="animate-ping-rec bg-primary opacity-100" />
    </span>
  );
}

/** The target's name with its version, said once: a name that already
 * carries the version stands alone. */
const targetLabel = (name: string, version: string | undefined) =>
  version && !name.includes(version) ? `${name} ${version}` : name;

/** What a run's item says under its name: its state, then how long since it
 * was played once started, else its target. */
function lineOf(row: RunRow, version: string | undefined) {
  const target = targetLabel(row.run.target, version);
  const played = row.state === "started" ? playedAgo(row) : undefined;
  return [STATE_LABELS[row.state], played ?? target].join(" · ");
}

/** The run as one nav item: its mark, name and line, current while its Play
 * page shows. It is the way to Play. */
function RunNav({ row }: { row: RunRow }) {
  const [targets] = useConfig.usePath("config.targets");
  const [status] = useSeeds.usePath("status.targets");
  const [tab] = useRoute.usePath("tab");
  const [seed] = useChecks.usePath("id");
  const [found] = useChecks.usePath("done");
  const [total] = useChecks.usePath("total");
  // Only the run the tracker follows has its checks read so far.
  const progress =
    row.seed && seed === row.seed.id ? { found, total } : undefined;
  const current = tab === "Play";
  return (
    <button
      type="button"
      aria-current={current ? "page" : undefined}
      onClick={() => go({ tab: "Play" })}
      className={cn(
        "flex w-full cursor-pointer items-center gap-2.5 rounded-md p-2 text-left text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover",
        current &&
          "bg-surface shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] hover:bg-surface",
      )}
    >
      <RunMark state={row.state} progress={progress} size="sm" />
      <span className="min-w-0 flex-1">
        <span className="block truncate font-semibold text-sm leading-[19px]">
          {row.run.name}
        </span>
        <span className="mt-px block truncate text-ink-faint text-xs leading-4">
          {lineOf(row, versionOf(row, targets))}
        </span>
      </span>
      {isPlaying(row, status) && <PlayingDot />}
    </button>
  );
}

/** Props for {@link RunHeader}. */
interface RunHeaderProps {
  /** The run's row, once read. */
  row: RunRow | undefined;
}

/** The top of the sidebar inside a run: the way back to Playthroughs, then
 * the run itself, which is the nav item for Play. */
export function RunHeader({ row }: RunHeaderProps) {
  return (
    <div className="mb-4 flex flex-col gap-2">
      <button
        type="button"
        onClick={() => go({ tab: "Play", run: null })}
        className="flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left font-medium text-[13.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover [&>svg]:size-4 [&>svg]:text-ink-muted"
      >
        <ArrowLeft aria-hidden />
        Playthroughs
      </button>
      {row && <RunNav row={row} />}
    </div>
  );
}
