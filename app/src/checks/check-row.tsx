import { Ellipsis } from "lucide-react";
import { memo } from "react";
import type { Row } from "@/bindings";
import { type Edit, isDone, nameOf } from "@/checks/rows";
import { AgeBadge, HintLine, RoomBadges, StatusIcon } from "@/checks/status";
import type { TrProps } from "@/checks/table";
import { cellClass } from "@/components/styles";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { rowId } from "@/shell/find/reveal";
import { mark, useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";
import { openCheckText } from "@/stores/shell";

/** Props for the components that show one check. */
interface RowProps {
  row: Row;
}

/** Skip, get by hand, note, rename or clear a check's mark, through the
 * row's request. Note and Rename open the text dialog. */
function MarkMenu({ row }: RowProps) {
  const marking = useRequest();
  const edit = (e: Edit) => openCheckText(row.spot.hash, e);
  const setMark = (m: Parameters<typeof mark>[1]) =>
    marking.run(() => mark(row.spot.hash, m));
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={`Mark ${nameOf(row)}`}
        >
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuItem onSelect={() => setMark({ kind: "Skipped" })}>
          Skip
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => setMark({ kind: "Got" })}>
          Got it
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => edit("Note")}>Note…</DropdownMenuItem>
        {row.flag !== null && (
          <DropdownMenuItem onSelect={() => edit("Name")}>
            Rename…
          </DropdownMenuItem>
        )}
        {row.mark && (
          <DropdownMenuItem onSelect={() => setMark(null)}>
            Clear Mark
          </DropdownMenuItem>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The row's status icon. While the game hasn't ticked the check, a
 * button that marks it got by hand, or clears that, through the row's
 * request. */
function GotToggle({ row }: RowProps) {
  const marking = useRequest();
  if (row.checked && row.by !== "Hand") return <StatusIcon row={row} />;
  const got = row.mark?.kind === "Got";
  return (
    <Tip tip={got ? "Clear got by hand" : "Got it"}>
      <button
        type="button"
        className="flex cursor-pointer rounded-full"
        aria-label={`Got ${nameOf(row)}`}
        aria-pressed={got}
        onClick={() =>
          marking.run(() => mark(row.spot.hash, got ? null : { kind: "Got" }))
        }
      >
        <StatusIcon row={row} />
      </button>
    </Tip>
  );
}

/** "hidden" until the game reports it, or "untracked" when it never will. */
function Unseen({ row }: RowProps) {
  const unseen = "text-ink-faint italic";
  if (row.tracked) return <span className={unseen}>hidden</span>;
  return (
    <Tooltip>
      <TooltipTrigger asChild tabIndex={0}>
        <span className={cn(unseen, "cursor-default")}>untracked</span>
      </TooltipTrigger>
      <TooltipContent>Its flag isn't known, so it never ticks</TooltipContent>
    </Tooltip>
  );
}

/** A check's row, with its own request for marking it: one mark at a
 * time, and why one failed shown in the row. Memoized: a store update
 * keeps every row it doesn't touch, so only the changed rows redraw. */
export const CheckRow = memo(function CheckRow({
  row,
  ...tr
}: RowProps & TrProps) {
  const devTools = useDevTools();
  const done = isDone(row);
  const picked = useChecks((s) => s.picked === row.spot.hash);
  return (
    <RequestProvider>
      <tr
        {...tr}
        id={rowId.check(row.spot.hash)}
        data-reveal
        className={cn(
          "transition-colors duration-(--duration-fast) hover:bg-surface-hover",
          done && "text-ink-faint",
          picked && "bg-surface-hover",
        )}
      >
        <td className={cn(cellClass, "w-10 pr-0")}>
          <GotToggle row={row} />
        </td>
        <Tip tip={devTools && `${row.spot.holder} ${row.spot.hash}`}>
          <td
            className={cn(
              cellClass,
              done && "line-through decoration-line-strong",
            )}
          >
            <span className="inline-flex items-center gap-1.5">
              <button
                type="button"
                className="cursor-pointer text-left hover:underline"
                aria-pressed={picked}
                onClick={() =>
                  useChecks.setPath("picked", picked ? null : row.spot.hash)
                }
              >
                {nameOf(row)}
              </button>
              <AgeBadge age={row.age} first={row.first} />
              <RoomBadges row={row} />
            </span>
            <HintLine row={row} />
          </td>
        </Tip>
        <td className={cellClass}>
          {row.checked ? (
            row.spot.item_name || row.spot.item
          ) : (
            <Unseen row={row} />
          )}
        </td>
        <td className={cn(cellClass, "text-ink-muted")}>
          {row.mark?.kind === "Skipped" && (
            <Badge shape="square">Skipped</Badge>
          )}
          {row.mark?.kind === "Note" && row.mark.text}
          {row.spot.given && !row.mark && (
            <Badge shape="square">Given at Start</Badge>
          )}
        </td>
        <td className={cn(cellClass, "w-12 text-right")}>
          <MarkMenu row={row} />
        </td>
      </tr>
    </RequestProvider>
  );
});
