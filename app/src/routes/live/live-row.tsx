import { ArrowRight, Check, Copy, VolumeX } from "lucide-react";
import { memo, type ReactNode, useState } from "react";
import { PICKED } from "@/components/log-view/line";
import { useLine } from "@/components/log-view/use-selection";
import { Tip } from "@/components/tip";
import { ARROW, clock, lineOf, type Row, unnamed } from "@/lib/live/rows";
import { useRequest } from "@/lib/request";
import { useCopied } from "@/lib/use-copied";
import { cn } from "@/lib/utils";
import { LabelInput } from "@/routes/live/label-input";
import { ROW_GRID } from "@/routes/live/use-columns";
import { useFresh } from "@/routes/live/use-fresh";
import { mute, useLive } from "@/stores/live";

/** Props for {@link LiveRow}. */
interface LiveRowProps {
  row: Row;
}

/** Whether two draws of a row read the same. Folding makes a folded row
 * afresh each time, so its object alone can't say. */
const sameRow = (a: LiveRowProps, b: LiveRowProps) =>
  a.row.id === b.row.id &&
  a.row.count === b.row.count &&
  a.row.change.change === b.row.change.change &&
  a.row.change.label === b.row.change.label;

/** One change: when, what, its kind and the change itself. An unnamed
 * value's name opens a label editor. Memoized, and it reads its own pick
 * and whether it's new since you last looked, so a new row redraws only
 * itself. */
export const LiveRow = memo(function LiveRow({ row }: LiveRowProps) {
  const { selected, pointer } = useLine(row.id);
  const fresh = useFresh(row.id);

  const c = row.change;

  return (
    <div
      data-line
      data-selected={selected || undefined}
      {...pointer}
      className={cn(
        ROW_GRID,
        PICKED,
        "group/row relative py-0.75 transition-colors duration-(--duration-fast) hover:bg-surface-hover",
        fresh && "animate-flash",
      )}
    >
      <span className="text-ink-faint tabular-nums">{clock(row.at)}</span>
      <NameCell row={row} />
      <span className="text-ink-faint">{c.kind}</span>
      <ChangeText change={c.change} count={row.count} />
      <RowActions row={row} />
    </div>
  );
}, sameRow);

/** Props for {@link NameCell}. */
interface NameCellProps {
  row: Row;
}

/** The value's name. An unnamed one opens a label editor. */
function NameCell({ row }: NameCellProps) {
  const [editing, setEditing] = useState(false);

  const c = row.change;

  return editing ? (
    <LabelInput change={c} onDone={() => setEditing(false)} />
  ) : unnamed(c) ? (
    <Tip tip="Rename this value">
      <button
        type="button"
        className="cursor-pointer truncate text-left text-ink-muted hover:underline"
        onClick={() => setEditing(true)}
      >
        <RowName row={row} />
      </button>
    </Tip>
  ) : (
    <span className="truncate">
      <RowName row={row} />
    </span>
  );
}

/** Props for {@link ChangeText}. */
interface ChangeTextProps {
  change: string;
  /** How many changes folded into it, when more than one. */
  count?: number;
}

/** "old -> new" as old, an arrow and new. Anything else as it came. */
function ChangeText({ change, count }: ChangeTextProps) {
  const at = change.indexOf(ARROW);

  return (
    <span className="break-all">
      {at < 0 ? (
        change
      ) : (
        <>
          <span className="text-ink-muted">{change.slice(0, at)}</span>
          <ArrowRight
            aria-label="to"
            className="mx-1.5 inline size-3 stroke-2 align-[-1px] text-ink-faint"
          />
          <span className="font-medium text-primary-ink">
            {change.slice(at + ARROW.length)}
          </span>
        </>
      )}
      {count && (
        <Tip focusable tip={`${count} changes in a row`}>
          <span className="ml-2 rounded-xs bg-surface-sunken px-1 text-ink-muted">
            ×{count}
          </span>
        </Tip>
      )}
    </span>
  );
}

/** Props for {@link RowActions}. */
interface RowActionsProps {
  row: Row;
}

/** A row's buttons, over the trailing edge while it's hovered or focused.
 * Mute only while recording, since it asks the session. */
function RowActions({ row }: RowActionsProps) {
  return (
    <span className="absolute inset-y-0 right-2 flex items-center gap-0.5 bg-surface-hover pl-2 group-data-selected/row:bg-primary-soft opacity-0 transition-opacity duration-(--duration-fast) focus-within:opacity-100 group-hover/row:opacity-100">
      <CopyRowButton row={row} />
      <MuteButton row={row} />
    </span>
  );
}

/** Props for {@link MuteButton}. */
interface MuteButtonProps {
  row: Row;
}

/** Mutes the value, only while recording. */
function MuteButton({ row }: MuteButtonProps) {
  const state = useLive((s) => s.status.state);

  const { run } = useRequest();

  if (state !== "Recording") return null;

  return (
    <RowButton
      label="Mute this value"
      onClick={() => run(() => mute(row.change.hash))}
    >
      <VolumeX />
    </RowButton>
  );
}

/** Props for {@link CopyRowButton}. */
interface CopyRowButtonProps {
  row: Row;
}

/** Copies the row, saying "Copied" for a moment. */
function CopyRowButton({ row }: CopyRowButtonProps) {
  const { copied, copy } = useCopied();

  return (
    <RowButton
      label={copied ? "Copied" : "Copy row"}
      onClick={() => copy("row", lineOf(row))}
    >
      {copied ? <Check /> : <Copy />}
    </RowButton>
  );
}

/** Props for {@link RowButton}. */
interface RowButtonProps {
  label: string;
  onClick: () => void;
  children: ReactNode;
}

/** A small icon button among a row's actions. */
function RowButton({ label, onClick, children }: RowButtonProps) {
  return (
    <Tip tip={label}>
      <button
        type="button"
        aria-label={label}
        onClick={onClick}
        className="grid size-5 cursor-pointer place-items-center rounded-xs text-ink-faint outline-none hover:bg-surface hover:text-ink focus-visible:ring-2 focus-visible:ring-focus [&_svg]:size-3.5"
      >
        {children}
      </button>
    </Tip>
  );
}

/** Props for {@link RowName}. */
interface RowNameProps {
  row: Row;
}

/** The value's name, marked when it came from a save, then its label. */
function RowName({ row }: RowNameProps) {
  const c = row.change;

  return (
    <>
      {row.save && (
        <span className="mr-1.5 rounded-xs bg-surface-sunken px-1 text-ink-muted">
          Save
        </span>
      )}
      {c.name}
      {c.label && <span className="ml-2 text-ink-muted">{c.label}</span>}
    </>
  );
}
