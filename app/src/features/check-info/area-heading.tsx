import { ChevronDown, ChevronRight } from "lucide-react";
import { Meter } from "@/components/meter";
import type { Fold } from "@/features/check-info/fold";
import type { Counts } from "@/lib/checks/rows";
import { KNOWN, lookClass } from "@/lib/checks/status-looks";
import { cn } from "@/lib/utils";

/** A heading cell's look: the row around it is the list's, which pins it
 * under the columns' names. */
const headingClass = "bg-surface px-3 pt-3 pb-2 text-left font-normal";

/** The look of a heading's name. */
const nameClass = "font-semibold text-[13.5px]";

/** What a heading counts beside its meter, which has the done ones. A check
 * logic says nothing of isn't counted. */
const STANDINGS = [
  { key: "in_logic", label: "available", className: lookClass("in_logic") },
  { key: "needs", label: "out of logic", className: lookClass("needs") },
  { key: "known", label: "known", className: KNOWN.className },
  { key: "skipped", label: "skipped", className: lookClass("skipped") },
] as const satisfies { key: keyof Counts; label: string; className: string }[];

/** Props for {@link AreaHeading}. */
interface AreaHeadingProps {
  name: string;
  fold?: Fold;
  done: number;
  total: number;
  /** How its checks stand now, each shown when there are any. */
  counts?: Counts;
  /** The heading's borders. */
  className?: string;
  /** Shown after the counts. */
  children?: React.ReactNode;
}

/** A group's heading cell, with its count. Its name is a button with a
 * chevron when it folds. */
export function AreaHeading({
  name,
  fold,
  done,
  total,
  counts,
  className,
  children,
}: AreaHeadingProps) {
  const Chevron = fold?.folded ? ChevronRight : ChevronDown;

  return (
    <th colSpan={5} className={cn(headingClass, className)}>
      <div className="flex items-center gap-3">
        {fold ? (
          <button
            type="button"
            className={cn(nameClass, "flex cursor-pointer items-center gap-1")}
            aria-expanded={!fold.folded}
            onClick={(e) => fold.onFold(e.altKey)}
          >
            <Chevron className="size-4" aria-hidden />
            {name}
          </button>
        ) : (
          <span className={nameClass}>{name}</span>
        )}
        <Meter value={done} max={total}>
          {done}/{total}
        </Meter>
        {STANDINGS.map(
          ({ key, label, className }) =>
            !!counts?.[key] && (
              <span
                key={key}
                className={cn("whitespace-nowrap text-xs", className)}
              >
                {counts[key]} {label}
              </span>
            ),
        )}
        {children}
      </div>
    </th>
  );
}
