import { memo } from "react";
import type { Row } from "@/bindings";
import { cellClass } from "@/components/styles";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import type { TrProps } from "@/features/check-info";
import {
  AgeBadge,
  HintLine,
  HoldsLine,
  RoomBadges,
  StatusIcon,
} from "@/features/check-info";
import { nearText, useNearby } from "@/lib/checks/nearby";
import { isDone, isKnown, itemSeen, nameOf } from "@/lib/checks/rows";
import { KNOWN } from "@/lib/checks/status-looks";
import { useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { rowId } from "@/lib/reveal";
import { cn } from "@/lib/utils";
import { RowActions } from "@/routes/checks/row-actions";
import { mark, useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";
import { useReadOnly } from "@/stores/tracked";

/** Props for the components that show one check. */
interface RowProps {
  row: Row;
}

/** A check's row, with its own request for marking it: one mark at a
 * time, and why one failed shown in the row. Its cells are memoized: a
 * store update keeps every row it doesn't touch, so only the changed rows
 * redraw. */
export const CheckRow = memo(function CheckRow({
  row,
  ...tr
}: RowProps & TrProps) {
  const picked = useChecks((s) => s.picked === row.spot.hash);

  return (
    <RequestProvider>
      <tr
        {...tr}
        id={rowId.check(row.spot.hash)}
        data-reveal
        className={cn(
          "group transition-colors duration-(--duration-fast) hover:bg-surface-hover",
          isDone(row) && "text-ink-faint",
          row.spot.excluded && "opacity-55",
          picked && "bg-surface-hover",
        )}
      >
        <CheckCells row={row} />
      </tr>
    </RequestProvider>
  );
});

/** The row's cells. Memoized apart from the `tr`: the list moves a row's
 * index as a search keeps fewer, and the cells have no use for it. */
const CheckCells = memo(function CheckCells({ row }: RowProps) {
  return (
    <>
      <td className={cn(cellClass, "w-10 pr-0")}>
        <GotToggle row={row} />
      </td>
      <NameCell row={row} />
      <td className={cellClass}>{itemSeen(row) ?? unseen(row)}</td>
      <td className={cn(cellClass, "text-ink-muted")}>
        {row.mark?.kind === "Skipped" && <Badge shape="square">Skipped</Badge>}
        {row.mark?.kind === "Note" && row.mark.text}
        {row.spot.given && !row.mark && (
          <Badge shape="square">Given at Start</Badge>
        )}
        {row.spot.excluded && (
          <Tip
            focusable
            tip="On your exclusion list: it holds filler only, and isn't counted"
          >
            <Badge shape="square">Filler only</Badge>
          </Tip>
        )}
      </td>
      <td className={cn(cellClass, "text-right")}>
        <Actions row={row} />
      </td>
    </>
  );
});

/** The row's actions, none in an agent's run. */
function Actions({ row }: RowProps) {
  const readOnly = useReadOnly();

  return !readOnly && <RowActions row={row} />;
}

/** The check's name cell, with the holder and hash on hover while dev
 * tools are on. Subscribes to the dev tools switch. */
function NameCell({ row }: RowProps) {
  const devTools = useDevTools();

  return (
    <Tip tip={devTools && `${row.spot.holder} ${row.spot.hash}`}>
      <td
        className={cn(
          cellClass,
          isDone(row) && "line-through decoration-line-strong",
        )}
      >
        <span className="inline-flex items-center gap-1.5">
          <NameButton row={row} />
          <KnownMark row={row} />
          <NearBadge hash={row.spot.hash} />
          <AgeBadge age={row.age} first={row.first} />
          <RoomBadges row={row} />
        </span>
        <HintLine row={row} />
        <HoldsLine row={row} />
      </td>
    </Tip>
  );
}

/** The check's name, a button that picks it, or lets go of it when it is
 * picked. Subscribes to whether it is the picked one. */
function NameButton({ row }: RowProps) {
  const picked = useChecks((s) => s.picked === row.spot.hash);

  return (
    <button
      type="button"
      className="cursor-pointer text-left hover:underline"
      aria-pressed={picked}
      onClick={() => useChecks.setPath("picked", picked ? null : row.spot.hash)}
    >
      {nameOf(row)}
    </button>
  );
}

/** Marks a check whose item Link saw but hasn't got. */
function KnownMark({ row }: RowProps) {
  if (!isKnown(row)) return null;

  return (
    <Tip tip="Link saw this item, and hasn't got it yet" focusable>
      <span className={cn("inline-flex", KNOWN.className)}>
        <KNOWN.icon className="size-3.5" aria-label="Known" />
      </span>
    </Tip>
  );
}

/** How far the check is from Link, while Nearest sorts the list. */
function NearBadge({ hash }: { hash: string }) {
  const near = useNearby((s) => s.nearby?.checks[hash]);

  if (!near) return null;

  return (
    <span className="text-ink-faint text-xs tabular-nums">
      {nearText(near)}
    </span>
  );
}

/** The row's status icon. While the game hasn't ticked the check, a
 * button that marks it got by hand, or clears that, through the row's
 * request. An agent's run takes no marks. */
function GotToggle({ row }: RowProps) {
  const readOnly = useReadOnly();
  const run = useRun();

  if (readOnly || (row.checked && row.by !== "Hand"))
    return <StatusIcon row={row} />;

  const got = row.mark?.kind === "Got";

  return (
    <Tip tip={got ? "Clear got by hand" : "Got it"}>
      <button
        type="button"
        className="flex cursor-pointer rounded-full"
        aria-label={`Got ${nameOf(row)}`}
        aria-pressed={got}
        onClick={() =>
          run(() => mark(row.spot.hash, got ? null : { kind: "Got" }))
        }
      >
        <StatusIcon row={row} />
      </button>
    </Tip>
  );
}

/** "hidden" until the game reports it, or "untracked" when it never will. */
function unseen(row: Row) {
  const style = "text-ink-faint italic";

  if (row.tracked) return <span className={style}>hidden</span>;

  return (
    <Tooltip>
      <TooltipTrigger asChild tabIndex={0}>
        <span className={cn(style, "cursor-default")}>untracked</span>
      </TooltipTrigger>
      <TooltipContent>Its flag isn't known, so it never ticks</TooltipContent>
    </Tooltip>
  );
}
