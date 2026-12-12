import {
  Check,
  Ellipsis,
  Eye,
  type LucideIcon,
  Pencil,
  SkipForward,
  StickyNote,
  X,
} from "lucide-react";
import { memo } from "react";
import type { Row } from "@/bindings";
import { nearText, useNearby } from "@/checks/nearby";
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

/** Props for the components that show one check. */
interface RowProps {
  row: Row;
}

/** One thing a row's actions do. */
interface Action {
  label: string;
  /** What a screen reader hears on its inline button. */
  aria: string;
  icon: LucideIcon;
  run: () => void;
  /** Left off the inline buttons: the status icon does it. */
  menuOnly?: boolean;
}

/** What can be done to `row`, through its request: skip, get by hand,
 * note, rename (a check with a flag), clear its mark (a marked one). Note
 * and Rename open the text dialog. */
function useActions(row: Row): Action[] {
  const marking = useRequest();
  const edit = (e: Edit) => openCheckText(row.spot.hash, e);
  const setMark = (m: Parameters<typeof mark>[1]) =>
    marking.run(() => mark(row.spot.hash, m));
  const name = nameOf(row);
  return [
    {
      label: "Skip",
      aria: `Skip ${name}`,
      icon: SkipForward,
      run: () => setMark({ kind: "Skipped" }),
    },
    {
      label: "Got it",
      aria: `Got it ${name}`,
      icon: Check,
      run: () => setMark({ kind: "Got" }),
      menuOnly: true,
    },
    {
      label: "Note…",
      aria: `Note on ${name}`,
      icon: StickyNote,
      run: () => edit("Note"),
    },
    ...(row.flag !== null
      ? [
          {
            label: "Rename…",
            aria: `Rename ${name}`,
            icon: Pencil,
            run: () => edit("Name"),
          },
        ]
      : []),
    ...(row.mark
      ? [
          {
            label: "Clear Mark",
            aria: `Clear the mark on ${name}`,
            icon: X,
            run: () => setMark(null),
          },
        ]
      : []),
  ];
}

/** A row's actions: icon buttons across the row where the list is wide
 * enough, else one menu. Both are drawn, and the list's width picks one
 * (a container query), so a resize needs no redraw. */
function RowActions({ row }: RowProps) {
  const actions = useActions(row);
  return (
    <>
      <span className="hidden justify-end gap-0.5 @4xl:flex">
        {actions
          .filter((a) => !a.menuOnly)
          .map((a) => (
            <Tip key={a.label} tip={a.label.replace("…", "")}>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={a.aria}
                className="text-ink-faint group-focus-within:text-ink group-hover:text-ink"
                onClick={a.run}
              >
                <a.icon />
              </Button>
            </Tip>
          ))}
      </span>
      <span className="@4xl:hidden">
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
            {actions.map((a) => (
              <DropdownMenuItem key={a.label} onSelect={a.run}>
                {a.label}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      </span>
    </>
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

/** A check Link has revealed out in the world but not collected yet: its
 * item is out, waiting for him. */
function KnownMark({ row }: RowProps) {
  if (!row.known || row.checked) return null;
  return (
    <Tip tip="Link revealed this item; he hasn't collected it yet" focusable>
      <span className="inline-flex text-ink-muted">
        <Eye className="size-3.5" aria-hidden />
        <span className="sr-only">Known, not collected</span>
      </span>
    </Tip>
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
          "group transition-colors duration-(--duration-fast) hover:bg-surface-hover",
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
              <KnownMark row={row} />
              <NearBadge hash={row.spot.hash} />
              <AgeBadge age={row.age} first={row.first} />
              <RoomBadges row={row} />
            </span>
            <HintLine row={row} />
          </td>
        </Tip>
        <td className={cellClass}>
          {row.checked || row.known ? (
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
        <td className={cn(cellClass, "text-right")}>
          <RowActions row={row} />
        </td>
      </tr>
    </RequestProvider>
  );
});
