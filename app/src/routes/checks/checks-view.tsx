import { Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Row } from "@/bindings";
import { InlineError } from "@/components/callout";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Help } from "@/components/help";
import { LoadGate } from "@/components/load-gate";
import { Meter } from "@/components/meter";
import { NoSeed } from "@/components/no-seed";
import { PanelPage } from "@/components/page-header";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { CheckDetail } from "@/features/check-info";
import { SORTS } from "@/lib/checks/nearby";
import { type Edit, FILTERS, nameOf } from "@/lib/checks/rows";
import { RequestProvider } from "@/lib/request-provider";
import { CheckList, FoldAll } from "@/routes/checks/list";
import { mark, useChecks } from "@/stores/checks";
import { label } from "@/stores/live";
import { closeCheckText, useShell } from "@/stores/shell";
import { usePlayingNow } from "@/stores/tracked";
import { useUi } from "@/stores/ui";

/** Props for {@link TextDialog}. */
interface TextDialogProps {
  edit: Edit;
  row: Row;
}

/** The check text dialog, while a check's note or name is edited and its
 * row is still there. */
function EditingText() {
  const editing = useShell((s) => s.checkText);
  const row = useChecks((s) =>
    editing ? s.rows.find((r) => r.spot.hash === editing.hash) : undefined,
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
      <RequestProvider inline>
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

/** Picks which rows show. */
function FilterPicker() {
  const [filter, setFilter] = useUi.usePath("checks.filter");
  return (
    <Segmented options={FILTERS} value={filter} onValueChange={setFilter} />
  );
}

/** Orders the areas: by name, or nearest Link first while the run plays.
 * A kept Nearest shows Area until the game is up. */
function SortPicker() {
  const [sort, setSort] = useUi.usePath("checks.sort");
  const playing = usePlayingNow();
  const options = useMemo(
    () =>
      SORTS.map((o) => (o.id === "near" ? { ...o, disabled: !playing } : o)),
    [playing],
  );
  return (
    <Tip tip={!playing && "Start the game to sort by where Link is"}>
      <span>
        <Segmented
          options={options}
          value={playing ? sort : "area"}
          onValueChange={setSort}
        />
      </span>
    </Tip>
  );
}

/** How many checks are done, of all of them. */
function Done() {
  const done = useChecks((s) => s.done);
  const total = useChecks((s) => s.total);
  return (
    <Meter value={done} max={total} className="text-[13px]">
      <span>
        <b className="font-semibold text-ink">{done}</b>/{total} done
      </span>
    </Meter>
  );
}

/** Whether a key press types into a field, where "/" is only a slash. */
const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable ||
    ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));

/** The search over areas and check names: a button by the help until a
 * click or "/" opens it, so it doesn't sit under the window's own search.
 * It stays open while it holds text. Escape clears and closes it. */
function Query() {
  const [query, setQuery] = useUi.usePath("checks.query");
  const [opened, setOpened] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "/" || e.metaKey || e.ctrlKey || e.altKey) return;
      if (typing(e.target)) return;
      e.preventDefault();
      setOpened(true);
      input.current?.focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => {
    if (opened) input.current?.focus();
  }, [opened]);
  if (!opened && query === "")
    return (
      <Tip tip="Search checks (/)">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Search checks"
          onClick={() => setOpened(true)}
        >
          <Search />
        </Button>
      </Tip>
    );
  return (
    <SearchInput
      ref={input}
      label="Filter checks"
      boxClassName="w-64 min-w-40 shrink"
      className="h-7"
      value={query}
      onChange={setQuery}
      onBlur={() => setOpened(false)}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        setQuery("");
        setOpened(false);
      }}
    />
  );
}

/** Every check in the open run's seed, ticked as Link opens them while it
 * plays, else as its last save has them. */
export function ChecksView() {
  const loaded = useChecks((s) => s.loaded);
  const error = useChecks((s) => s.error);
  return (
    <LoadGate loaded={loaded} error={error}>
      <Checks />
    </LoadGate>
  );
}

/** The loaded checks, or where to make a seed when the run has none. */
function Checks() {
  const seeded = useChecks((s) => s.id !== null);
  const error = useChecks((s) => s.error);
  if (!seeded) return <NoSeed />;
  return (
    <PanelPage
      barClassName="gap-x-4"
      bar={
        <>
          <FilterPicker />
          <SortPicker />
          <Done />
          <span className="ml-auto flex items-center gap-2">
            <FoldAll />
            <Query />
            <Help topic="checks" />
          </span>
        </>
      }
    >
      <InlineError error={error} className="px-3 pt-2" />
      <CheckList />
      <CheckDetail />
      <EditingText />
    </PanelPage>
  );
}
