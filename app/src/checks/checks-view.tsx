import { Ellipsis } from "lucide-react";
import { memo, useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { Row } from "@/bindings";
import { CheckDetail } from "@/checks/detail";
import { EntranceRows } from "@/checks/entrance-rows";
import { AreaPills, ElsewhereRows, StoneRows } from "@/checks/hint-rows";
import {
  type Area,
  areas,
  type Edit,
  FILTERS,
  isDone,
  nameOf,
} from "@/checks/rows";
import { AgeBadge, HintLine, RoomBadges, StatusIcon } from "@/checks/status";
import { areaHints } from "@/checks/stones";
import { AreaHeading } from "@/checks/table";
import { InlineError } from "@/components/callout";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Help } from "@/components/help";
import { LoadGate } from "@/components/load-gate";
import { Meter } from "@/components/meter";
import { NoSeed } from "@/components/no-seed";
import { RequestError } from "@/components/request-error";
import { SearchInput } from "@/components/search-input";
import { cellClass, tableClass } from "@/components/styles";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Segmented } from "@/components/ui/segmented";
import { Switch } from "@/components/ui/switch";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { rowId } from "@/shell/find/reveal";
import { PanelPage } from "@/shell/page-header";
import { mark, useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";
import { label } from "@/stores/live";
import { closeCheckText, openCheckText, useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Props for {@link TextDialog}. */
interface TextDialogProps {
  edit: Edit;
  row: Row;
}

/** The check text dialog, while a check's note or name is edited and its
 * row is still there. */
function EditingText() {
  const [editing] = useShell.usePath("checkText");
  const row = useChecks((s) =>
    s.rows.find((r) => r.spot.hash === editing?.hash),
  );
  if (!editing || !row) return null;
  // Another check or field starts a fresh form.
  return (
    <TextDialog
      key={`${editing.edit} ${editing.hash}`}
      edit={editing.edit}
      row={row}
    />
  );
}

/** One line of text on a check. Saving it blank clears it. */
function TextDialog({ edit, row }: TextDialogProps) {
  return (
    <BasicDialog
      open
      onClose={closeCheckText}
      title={`${edit === "Name" ? "Rename" : "Note on"} ${nameOf(row)}`}
    >
      <RequestProvider>
        <TextForm edit={edit} row={row} />
      </RequestProvider>
    </BasicDialog>
  );
}

/** Saves a name as the flag's label, as the Live tab does, or a note as
 * the row's mark. */
function saveText(edit: Edit, row: Row, text: string) {
  if (edit === "Note")
    return mark(row.spot.hash, text ? { kind: "Note", text } : null);
  return row.flag === null ? Promise.resolve() : label(row.flag, text);
}

/** The text dialog's form, saving through the request around it. */
function TextForm({ edit, row }: TextDialogProps) {
  const [text, setText] = useState(
    edit === "Name"
      ? (row.label ?? "")
      : row.mark?.kind === "Note"
        ? row.mark.text
        : "",
  );
  return (
    <RequestForm
      onSubmit={async () => {
        await saveText(edit, row, text.trim());
        closeCheckText();
      }}
    >
      <Input
        clearable={false}
        autoFocus
        aria-label={edit}
        placeholder={edit}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
    </RequestForm>
  );
}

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
const CheckRow = memo(function CheckRow({ row }: RowProps) {
  const devTools = useDevTools();
  const done = isDone(row);
  const picked = useChecks((s) => s.picked === row.spot.hash);
  return (
    <RequestProvider>
      <tr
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
          <RequestError />
        </td>
        <td className={cn(cellClass, "w-12 text-right")}>
          <MarkMenu row={row} />
        </td>
      </tr>
    </RequestProvider>
  );
});

/** Props for {@link AreaRows}. */
interface AreaRowsProps {
  area: Area;
}

/** Whether two draws of an area read the same. Grouping makes each area
 * afresh, but keeps the rows themselves. */
const sameArea = ({ area: a }: AreaRowsProps, { area: b }: AreaRowsProps) =>
  a.name === b.name &&
  a.done === b.done &&
  a.total === b.total &&
  a.inLogic === b.inLogic &&
  a.rows.length === b.rows.length &&
  a.rows.every((r, i) => r === b.rows[i]);

/** The read stones' hints at `area`, redrawn only when one of them
 * changes. */
function AreaHints({ area }: { area: string }) {
  const items = useChecks(
    useShallow((s) => areaHints(s.stones, s.rows, area).map((h) => h.item)),
  );
  const done = useChecks(
    useShallow((s) => areaHints(s.stones, s.rows, area).map((h) => h.done)),
  );
  const hints = useMemo(
    () => items.map((item, i) => ({ item, done: done[i] === true })),
    [items, done],
  );
  return <AreaPills hints={hints} />;
}

/** An area's heading, with its count and the read stones' hints at it,
 * over its checks. Memoized, so an area nothing changed in skips its
 * redraw. */
const AreaRows = memo(function AreaRows({ area }: AreaRowsProps) {
  return (
    <tbody className="group/area">
      <AreaHeading
        name={area.name}
        done={area.done}
        total={area.total}
        inLogic={area.inLogic}
        className="border-line-strong border-t group-first/area:border-t-0"
      >
        <AreaHints area={area.name} />
      </AreaHeading>
      {area.rows.map((r) => (
        <CheckRow key={r.spot.hash} row={r} />
      ))}
    </tbody>
  );
}, sameArea);

/** Picks which rows show. */
function FilterPicker() {
  const [filter, setFilter] = useUi.usePath("checks.filter");
  return (
    <Segmented options={FILTERS} value={filter} onValueChange={setFilter} />
  );
}

/** Whether the check detail shows what each check holds. */
function SpoilersSwitch() {
  const [spoilers, setSpoilers] = useUi.usePath("checks.spoilers");
  return (
    <div className="flex items-center gap-2">
      <Switch
        id="checks-spoilers"
        checked={spoilers}
        onCheckedChange={setSpoilers}
      />
      <Label htmlFor="checks-spoilers" className="text-xs">
        Spoilers
      </Label>
    </div>
  );
}

/** How many checks are done, of all of them. */
function Done() {
  const [done] = useChecks.usePath("done");
  const [total] = useChecks.usePath("total");
  return (
    <Meter value={done} max={total} className="text-[13px]">
      <span>
        <b className="font-semibold text-ink">{done}</b>/{total} done
      </span>
    </Meter>
  );
}

/** The search over areas and check names. */
function Query() {
  const [query, setQuery] = useUi.usePath("checks.query");
  return (
    <SearchInput
      label="Filter checks"
      boxClassName="ml-auto min-w-40 max-w-64 flex-1"
      className="h-7"
      value={query}
      onChange={setQuery}
    />
  );
}

/** The columns' names, pinned over the rows. The area headings pin just
 * below, at `top-8`. */
function Columns() {
  const head = "sticky top-0 z-2 h-8 border-line border-b bg-surface px-3";
  return (
    <thead>
      <tr className="text-left font-medium text-ink-muted text-xs">
        <th className={cn(head, "w-10 pr-0")}>
          <span className="sr-only">Done</span>
        </th>
        <th className={head}>Name</th>
        <th className={head}>Contents</th>
        <th className={head}>Note</th>
        <th className={cn(head, "w-12")}>
          <span className="sr-only">Actions</span>
        </th>
      </tr>
    </thead>
  );
}

/** The shuffled doors, the stones and Link's items elsewhere, then the
 * shown checks by area. */
function Areas() {
  const [rows] = useChecks.usePath("rows");
  const [query] = useUi.usePath("checks.query");
  const [filter] = useUi.usePath("checks.filter");
  const shown = useMemo(
    () => areas(rows, query, filter),
    [rows, query, filter],
  );
  return (
    <table className={tableClass}>
      <Columns />
      <EntranceRows />
      <StoneRows />
      <ElsewhereRows />
      {shown.map((a) => (
        <AreaRows key={a.name} area={a} />
      ))}
    </table>
  );
}

/** Every check in the installed seed, ticked as Link opens them. */
export function ChecksView() {
  const [loaded] = useChecks.usePath("loaded");
  const [error] = useChecks.usePath("error");
  return (
    <LoadGate loaded={loaded} error={error}>
      <Checks />
    </LoadGate>
  );
}

/** The loaded checks, or where to make a seed when none is installed. */
function Checks() {
  const installed = useChecks((s) => s.id !== null);
  const [error] = useChecks.usePath("error");
  if (!installed) return <NoSeed />;
  return (
    <PanelPage
      barClassName="gap-x-4"
      bar={
        <>
          <FilterPicker />
          <Done />
          <Query />
          <SpoilersSwitch />
          <span className="ml-auto flex">
            <Help topic="checks" />
          </span>
        </>
      }
    >
      <InlineError error={error} className="px-3 pt-2" />
      <div className="min-h-0 flex-1 overflow-auto">
        <Areas />
      </div>
      <CheckDetail />
      <EditingText />
    </PanelPage>
  );
}
