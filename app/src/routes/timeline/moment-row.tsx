import { ArrowRight } from "lucide-react";
import type { Moment } from "@/bindings";
import { GotArt } from "@/features/tracker";
import { elapsed } from "@/lib/timeline/layout";
import { cn } from "@/lib/utils";

/** The time a check or load happened, on the clock. */
const clock = (seconds: number) =>
  new Date(seconds * 1000).toLocaleTimeString(undefined, {
    timeStyle: "medium",
  });

/** Props for {@link MomentRow}. */
interface MomentRowProps {
  moment: Moment;
  /** Seconds since the run's first moment. Left out for a check with no
   * time. */
  elapsed?: number;
}

/** A check, with the art of what it gave and where on a second line, or
 * an area load, muted. The clock and the time since the start each get a
 * column of their own, so neither wraps. */
export function MomentRow({ moment, elapsed: since }: MomentRowProps) {
  const { time, what } = moment;
  const area = what.kind === "area";

  return (
    <div
      className={cn(
        "grid grid-cols-[6rem_4.5rem_minmax(0,1fr)] items-center gap-x-4 px-5",
        area ? "py-2.5" : "py-3.5",
      )}
    >
      <span className="whitespace-nowrap font-mono text-ink-faint text-xs tabular-nums">
        {time !== null && clock(time)}
      </span>
      <span className="whitespace-nowrap font-mono text-ink-muted text-xs tabular-nums">
        {since !== undefined && elapsed(since)}
      </span>
      <div className="flex min-w-0 items-center gap-3">
        <span className="flex size-8 shrink-0 items-center justify-center">
          {what.kind === "check" ? (
            <GotArt got={what.got} />
          ) : (
            <ArrowRight aria-hidden className="size-4 text-ink-faint" />
          )}
        </span>
        {what.kind === "check" ? (
          <div className="min-w-0">
            <p className="truncate font-medium text-sm">{what.item_name}</p>
            <p className="truncate text-ink-muted text-xs">
              {what.name} · {what.area_name}
            </p>
          </div>
        ) : (
          <span className="min-w-0 truncate text-[13px] text-ink-muted">
            {what.area_name}
            {what.age && ` (${what.age.toLowerCase()})`}
          </span>
        )}
      </div>
    </div>
  );
}
