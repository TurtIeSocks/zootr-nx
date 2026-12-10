import { ChevronDown, ChevronRight } from "lucide-react";
import { Meter } from "@/components/meter";
import { cn } from "@/lib/utils";

/** What the list puts on each row it draws: its index and size, which it
 * measures by. */
export type TrProps = React.ComponentPropsWithoutRef<"tr">;

/** A heading cell's look: the row around it is the list's, which pins it
 * under the columns' names. */
const headingClass = "bg-surface px-3 pt-3 pb-2 text-left font-normal";

/** Props for {@link AreaHeading}. */
interface AreaHeadingProps {
  name: string;
  done: number;
  total: number;
  /** How many are in logic now, shown when any are. */
  inLogic?: number;
  /** The heading's borders. */
  className?: string;
  /** Shown after the counts. */
  children?: React.ReactNode;
}

/** A group's heading cell, with its count. */
export function AreaHeading({
  name,
  done,
  total,
  inLogic,
  className,
  children,
}: AreaHeadingProps) {
  return (
    <th colSpan={5} className={cn(headingClass, className)}>
      <div className="flex items-center gap-3">
        <span className="font-semibold text-[13.5px]">{name}</span>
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

/** Props for {@link SectionHeading}. */
interface SectionHeadingProps {
  text: string;
  folded?: boolean;
  onFold?: () => void;
  /** The heading's borders. */
  className?: string;
}

/** A section's heading cell over the areas, its text a button when it
 * folds. */
export function SectionHeading({
  text,
  folded,
  onFold,
  className,
}: SectionHeadingProps) {
  const Chevron = folded ? ChevronRight : ChevronDown;
  return (
    <th colSpan={5} className={cn(headingClass, className)}>
      {onFold ? (
        <button
          type="button"
          className="flex cursor-pointer items-center gap-1 font-semibold text-[13.5px]"
          aria-expanded={!folded}
          onClick={onFold}
        >
          <Chevron className="size-4" aria-hidden />
          {text}
        </button>
      ) : (
        <span className="font-semibold text-[13.5px]">{text}</span>
      )}
    </th>
  );
}
