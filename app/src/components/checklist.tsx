import { Children, type ReactNode, useId } from "react";
import { Fold } from "@/components/fold";
import { ChangedDot } from "@/components/ui/badge";
import { Checkbox } from "@/components/ui/checkbox";
import { WhyButton } from "@/components/why-button";
import { cn } from "@/lib/utils";

/** One on/off item of a checklist. */
export interface ChecklistItemProps {
  /** The checkbox's id, which the search reveals. */
  control?: string;
  label: string;
  /** A line under the label. */
  description?: string;
  /** Badges and pips at the trailing edge. */
  tags?: ReactNode;
  on: boolean;
  /** Marks the item with the gold dot: it differs from what drift
   * measures from. */
  changed?: boolean;
  /** Forced on, and why. */
  locked?: boolean;
  onChange: (on: boolean) => void;
}

/** Past this many items, a list takes two columns. */
const TWO_COLUMNS = 6;

/** Props for {@link Checklist}. */
export interface ChecklistProps {
  /** Keys whether it's open. */
  id: string;
  title: string;
  description?: string;
  /** The count at the header's trailing edge, kept visible while it's
   * closed. */
  meta: string;
  /** Lines under the tools, such as why items are locked. */
  note?: ReactNode;
  /** All and None over the items. */
  allNone: Pick<AllNoneProps, "would" | "onPick">;
  /** The items, each a {@link ChecklistItem}. */
  children: ReactNode;
}

/** Many on/off items of one kind in a section of their own. Each item
 * comes in drawn, so one can read its own state and redraw alone. */
export function Checklist({
  id,
  title,
  description,
  meta,
  note,
  allNone,
  children,
}: ChecklistProps) {
  return (
    <Fold id={id} title={title} description={description} meta={meta}>
      <AllNone of={title} {...allNone} />
      {note && <div className="pr-4 pb-2 pl-11 empty:hidden">{note}</div>}
      <div
        className={cn(
          "grid gap-x-2 px-2 pb-2",
          Children.count(children) >= TWO_COLUMNS && "grid-cols-2",
        )}
      >
        {children}
      </div>
    </Fold>
  );
}

/** Props for {@link AllNone}. */
export interface AllNoneProps {
  /** The section's title, which each button's name ends with. */
  of: string;
  /** Whether turning the section's toggles on (or off) changes any. */
  would: (on: boolean) => boolean;
  /** Turns the section's toggles on, or off. */
  onPick: (on: boolean) => void;
  /** What each button says when it would change nothing, for a section
   * that isn't toggles. */
  already?: (on: boolean) => string;
  /** What each button does, as its tip. */
  tip?: (on: boolean) => ReactNode;
  /** Classes on top of its own, for a place that isn't under a header. */
  className?: string;
}

const toggled = (on: boolean) =>
  `Every toggle here is already ${on ? "on" : "off"}`;

/** All and None, under a section's header. Each says why when every
 * toggle it would change is already there, or held by a parent. */
export function AllNone({
  of,
  would,
  onPick,
  already = toggled,
  tip,
  className,
}: AllNoneProps) {
  return (
    <div className={cn("flex items-center gap-1 pr-4 pb-2 pl-9", className)}>
      {(["All", "None"] as const).map((word) => {
        const on = word === "All";
        return (
          <WhyButton
            key={word}
            variant="ghost"
            size="sm"
            aria-label={`${word} in ${of}`}
            why={!would(on) && already(on)}
            tip={tip?.(on)}
            onClick={() => onPick(on)}
          >
            {word}
          </WhyButton>
        );
      })}
    </div>
  );
}

/** One item: a checkbox that the whole row toggles. */
export function ChecklistItem({ onChange, ...item }: ChecklistItemProps) {
  const name = useId();

  return (
    // Clicking anywhere on the row toggles the checkbox it wraps.
    // biome-ignore lint/a11y/noLabelWithoutControl: the Radix checkbox inside is a button, which a label can wrap
    <label
      data-reveal
      className={cn(
        "flex min-h-9 items-center gap-3 rounded-sm px-2 py-1.5 text-[13px] leading-[18px] transition-colors duration-(--duration-fast) hover:bg-surface-hover",
        item.locked ? "text-ink-muted" : "cursor-pointer",
      )}
    >
      <Checkbox
        id={item.control}
        aria-labelledby={name}
        checked={item.on}
        disabled={item.locked}
        onCheckedChange={(on) => onChange(on === true)}
      />
      <span className="min-w-0 flex-1">
        <span id={name}>{item.label}</span>
        {item.changed && (
          <span role="img" aria-label="changed" className="ml-1.5">
            <ChangedDot />
          </span>
        )}
        {item.description && (
          <span className="block text-ink-faint text-xs">
            {item.description}
          </span>
        )}
      </span>
      {item.tags && (
        <span className="flex items-center gap-1.5">{item.tags}</span>
      )}
    </label>
  );
}
