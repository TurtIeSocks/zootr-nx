import { ArrowLeft } from "lucide-react";
import type { RunRow } from "@/bindings";
import { ago } from "@/lib/format";
import { isPlaying, STATE_LABELS, versionOf } from "@/lib/runs";
import { Ping } from "@/shell/status-pill";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";
import { go } from "@/stores/shell";

/** A run's state for its header: "Ready", or "Played 2h ago". */
function stateText(row: RunRow) {
  const { played } = row.run;
  return row.state === "started" && played
    ? `Played ${ago(played * 1000)}`
    : STATE_LABELS[row.state];
}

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

/** Props for {@link RunHeader}. */
interface RunHeaderProps {
  /** The run's row, once read. */
  row: RunRow | undefined;
}

/** The top of the sidebar inside a run: the way back to Playthroughs, the
 * run's name, and its target, version and state. */
export function RunHeader({ row }: RunHeaderProps) {
  const [targets] = useConfig.usePath("config.targets");
  const [status] = useSeeds.usePath("status.targets");
  const [installed] = useSeeds.usePath("history.installed");
  const version = row && versionOf(row, targets);
  return (
    <div className="mb-4 flex flex-col gap-1">
      <button
        type="button"
        onClick={() => go({ tab: "Play", run: null })}
        className="flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left font-medium text-[13.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover [&>svg]:size-4 [&>svg]:text-ink-muted"
      >
        <ArrowLeft aria-hidden />
        Playthroughs
      </button>
      {row && (
        <div className="px-2">
          <div className="flex items-center gap-2">
            <p className="min-w-0 flex-1 truncate font-semibold text-[15px] text-ink">
              {row.run.name}
            </p>
            {isPlaying(row, status, installed) && <PlayingDot />}
          </div>
          <p className="truncate text-ink-muted text-xs">
            {[`${row.run.target} ${version ?? ""}`.trim(), stateText(row)].join(
              " · ",
            )}
          </p>
        </div>
      )}
    </div>
  );
}
