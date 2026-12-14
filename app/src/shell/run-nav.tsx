import type { RunRow } from "@/bindings";
import { Ping } from "@/components/status-pill";
import { RunProgressMark } from "@/features/runs";
import { isPlaying, playedAgo, STATE_LABELS, versionOf } from "@/lib/runs";
import { cn } from "@/lib/utils";
import { useConfig } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { go } from "@/stores/shell";

/** The run as one nav item: its mark, name and line, current while its Play
 * page shows. It is the way to Play. */
export function RunNav({ row }: { row: RunRow }) {
  const tab = useRoute((s) => s.tab);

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
      <RunProgressMark row={row} size="sm" />
      <span className="min-w-0 flex-1">
        <span className="block truncate font-semibold text-sm leading-[19px]">
          {row.run.name}
        </span>
        <RunLine row={row} />
      </span>
      <PlayingDot row={row} />
    </button>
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

/** The run's line under its name. It reads the target's version, so a
 * config change draws it alone. */
function RunLine({ row }: { row: RunRow }) {
  const version = useConfig((s) => versionOf(row, s.config.targets));

  return (
    <span className="mt-px block truncate text-ink-faint text-xs leading-4">
      {lineOf(row, version)}
    </span>
  );
}

/** A pulsing dot while the run's game plays. It reads the targets, so a
 * game starting draws it alone. */
function PlayingDot({ row }: { row: RunRow }) {
  const playing = useSeeds((s) => isPlaying(row, s.status.targets));

  if (!playing) return null;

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
