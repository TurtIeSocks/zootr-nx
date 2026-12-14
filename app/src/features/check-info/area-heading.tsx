import { ChevronDown, ChevronRight } from "lucide-react";
import { Meter } from "@/components/meter";
import type { Fold } from "@/features/check-info/fold";
import { cn } from "@/lib/utils";

/** A heading cell's look: the row around it is the list's, which pins it
 * under the columns' names. */
const headingClass = "bg-surface px-3 pt-3 pb-2 text-left font-normal";

/** The look of a heading's name. */
const nameClass = "font-semibold text-[13.5px]";

/** Props for {@link AreaHeading}. */
interface AreaHeadingProps {
  name: string;
  fold?: Fold;
  done: number;
  total: number;
  /** How many are in logic now, shown when any are. */
  inLogic?: number;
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
  inLogic,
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
        {!!inLogic && (
          <span className="text-info-ink text-xs">{inLogic} available</span>
        )}
        {children}
      </div>
    </th>
  );
}
