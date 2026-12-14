import type { ReactNode } from "react";
import type { RunRow } from "@/bindings";
import {
  playedFor,
  useRunFound,
  useRunPlayed,
  useRunRewards,
  useRunSongs,
  useRunTotal,
} from "@/features/runs";
import { count } from "@/lib/format";
import { cn } from "@/lib/utils";

/** A started run's four tiles: checks, dungeon rewards, songs and time
 * played, from the save slot its card's picker shows. */
export function RunStats({ row }: { row: RunRow }) {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="grid grid-cols-[2fr_1fr_1fr_1fr] gap-3">
        <ChecksStat row={row} />
        <RewardsStat row={row} />
        <SongsStat row={row} />
        <PlayedStat row={row} />
      </div>
    </div>
  );
}

/** The checks tile, with a bar of how many are found. Subscribes to the
 * checks found and in all. */
function ChecksStat({ row }: { row: RunRow }) {
  const found = useRunFound(row);
  const total = useRunTotal(row);

  const share = total && found !== undefined ? found / total : 0;

  return (
    <Stat label="Checks" value={found?.toLocaleString("en-US")} of={total}>
      <span
        aria-hidden
        className="mt-auto h-1.5 overflow-hidden rounded-full bg-surface-sunken ring-1 ring-line-strong ring-inset"
      >
        <span
          className="block h-full rounded-full bg-primary"
          style={{ width: `${share * 100}%` }}
        />
      </span>
    </Stat>
  );
}

/** The dungeon rewards tile. Subscribes to the rewards held. */
function RewardsStat({ row }: { row: RunRow }) {
  return <PipsStat label="Dungeon rewards" of={9} value={useRunRewards(row)} />;
}

/** The songs tile. Subscribes to the songs held. */
function SongsStat({ row }: { row: RunRow }) {
  return <PipsStat label="Songs" of={12} value={useRunSongs(row)} />;
}

/** The time played tile, with the run's sessions under it. Subscribes to
 * the time played. */
function PlayedStat({ row }: { row: RunRow }) {
  const played = useRunPlayed(row);

  return (
    <Stat
      label="Played"
      value={played === undefined ? undefined : playedFor(played)}
    >
      <span className="text-ink-muted text-xs">
        {count(row.run.launches ?? 0, "session")}
      </span>
    </Stat>
  );
}

/** A tile of a count out of `of`, with a dot for each. */
function PipsStat({
  label,
  of,
  value,
}: {
  label: string;
  of: number;
  value: number | undefined;
}) {
  return (
    <Stat label={label} value={value} of={of}>
      {/* `value` of `of` as a row of dots, hidden from screen readers since
          the number says it. */}
      <span aria-hidden className="flex gap-1">
        {Array.from({ length: of }, (_, i) => (
          <i
            // biome-ignore lint/suspicious/noArrayIndexKey: the dots never move
            key={i}
            data-on={i < (value ?? 0) || undefined}
            className="size-2 rounded-full bg-surface-sunken ring-1 ring-line-strong ring-inset data-on:bg-primary data-on:ring-primary"
          />
        ))}
      </span>
    </Stat>
  );
}

/** Props for {@link Stat}. */
interface StatProps {
  label: string;
  /** The number, or nothing while it isn't known. */
  value?: number | string;
  /** What it's of, after the number. */
  of?: number;
  className?: string;
  children?: ReactNode;
}

/** One tile: its label, a large number and what's drawn under it. */
function Stat({ label, value, of, className, children }: StatProps) {
  return (
    <section
      aria-label={label}
      className={cn(
        "flex min-w-0 flex-col gap-1.5 rounded-lg border border-line bg-surface p-4 shadow-xs",
        className,
      )}
    >
      <h3 className="type-overline">{label}</h3>
      <p className="font-semibold text-[22px] text-ink tabular-nums leading-7">
        {value ?? "–"}
        {value !== undefined && of !== undefined && (
          <small className="ml-1 font-normal text-ink-faint text-sm">
            of {of.toLocaleString("en-US")}
          </small>
        )}
      </p>
      {children}
    </section>
  );
}
