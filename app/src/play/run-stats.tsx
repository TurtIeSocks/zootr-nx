import type { ReactNode } from "react";
import type { RunRow } from "@/bindings";
import { count } from "@/lib/format";
import { cn } from "@/lib/utils";
import { SlotPicker } from "@/play/slot-picker";
import { useRunProgress } from "@/playthroughs/progress";
import { playedFor } from "@/playthroughs/row-text";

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

/** `on` of `of` as a row of dots, hidden from screen readers since the
 * number says it. */
function Pips({ on, of }: { on: number; of: number }) {
  return (
    <span aria-hidden className="flex gap-1">
      {Array.from({ length: of }, (_, i) => (
        <i
          // biome-ignore lint/suspicious/noArrayIndexKey: the dots never move
          key={i}
          data-on={i < on || undefined}
          className="size-2 rounded-full bg-surface-sunken ring-1 ring-line-strong ring-inset data-on:bg-primary data-on:ring-primary"
        />
      ))}
    </span>
  );
}

/** A started run's four tiles: checks, dungeon rewards, songs and time
 * played, from the save slot it shows, with the picker for that slot. */
export function RunStats({ row }: { row: RunRow }) {
  const progress = useRunProgress(row);
  const share = progress?.total ? progress.found / progress.total : 0;
  const played = progress?.played;
  return (
    <div className="flex flex-col gap-1.5">
      <SlotPicker row={row} />
      <div className="grid grid-cols-[2fr_1fr_1fr_1fr] gap-3">
        <Stat
          label="Checks"
          value={progress?.found.toLocaleString("en-US")}
          of={progress?.total}
        >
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
        <Stat label="Dungeon rewards" value={progress?.rewards} of={9}>
          <Pips on={progress?.rewards ?? 0} of={9} />
        </Stat>
        <Stat label="Songs" value={progress?.songs} of={12}>
          <Pips on={progress?.songs ?? 0} of={12} />
        </Stat>
        <Stat
          label="Played"
          value={played === undefined ? undefined : playedFor(played)}
        >
          <span className="text-ink-muted text-xs">
            {count(row.run.launches ?? 0, "session")}
          </span>
        </Stat>
      </div>
    </div>
  );
}
