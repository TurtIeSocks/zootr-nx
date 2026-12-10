import { ChevronDown, ChevronRight } from "lucide-react";
import { Meter } from "@/components/meter";
import { cn } from "@/lib/utils";

/** What the list puts on each row it draws: its index and size, which it
 * measures by. */
export type TrProps = React.ComponentPropsWithoutRef<"tr">;

/** A heading cell's look: the row around it is the list's, which pins it
 * under the columns' names. */
const headingClass = "bg-surface px-3 pt-3 pb-2 text-left font-normal";

/** A heading's fold: whether its rows are hidden, and what a click on its
 * name does (Option held folds every area). */
export interface Fold {
  folded: boolean;
  onFold: (every: boolean) => void;
}

/** A heading's name, a button with a chevron when it folds. */
function FoldName({ text, fold }: { text: string; fold?: Fold }) {
  const name = "font-semibold text-[13.5px]";
  if (!fold) return <span className={name}>{text}</span>;
  const Chevron = fold.folded ? ChevronRight : ChevronDown;
  return (
    <button
      type="button"
      className={cn(name, "flex cursor-pointer items-center gap-1")}
      aria-expanded={!fold.folded}
      onClick={(e) => fold.onFold(e.altKey)}
    >
      <Chevron className="size-4" aria-hidden />
      {text}
    </button>
  );
}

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

/** A group's heading cell, with its count. */
export function AreaHeading({
  name,
  fold,
  done,
  total,
  inLogic,
  className,
  children,
}: AreaHeadingProps) {
  return (
    <th colSpan={5} className={cn(headingClass, className)}>
      <div className="flex items-center gap-3">
        <FoldName text={name} fold={fold} />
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
  fold?: Fold;
  /** The heading's borders. */
  className?: string;
}

/** A section's heading cell over the areas. */
export function SectionHeading({ text, fold, className }: SectionHeadingProps) {
  return (
    <th colSpan={5} className={cn(headingClass, className)}>
      <FoldName text={text} fold={fold} />
    </th>
  );
}
