import { Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Row } from "@/bindings";
import { CheckDetail } from "@/checks/detail";
import { CheckList, FoldAll } from "@/checks/list";
import { SORTS } from "@/checks/nearby";
import { type Edit, FILTERS, type KnownFilter, nameOf } from "@/checks/rows";
import { InlineError } from "@/components/callout";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Help } from "@/components/help";
import { LoadGate } from "@/components/load-gate";
import { Meter } from "@/components/meter";
import { NoSeed } from "@/components/no-seed";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { RequestProvider } from "@/lib/request-provider";
import { PanelPage } from "@/shell/page-header";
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

/** The known filter beside the picker: every check, only the ones Link
 * knows, or the ones he knows hidden. One button cycles the three, and it
 * narrows whichever filter the picker holds. */
const KNOWN_STATES: Record<KnownFilter, { label: string; next: KnownFilter }> =
  {
    all: { label: "Known", next: "only" },
    only: { label: "Only known", next: "hide" },
    hide: { label: "Hide known", next: "all" },
  };

function KnownToggle() {
  const [known, setKnown] = useUi.usePath("checks.known");
  const { label, next } = KNOWN_STATES[known];
  return (
    <Tip tip="Cycle the known filter: every check, only the known ones, or the known ones hidden">
      <Button
        size="sm"
        variant={known === "all" ? "secondary" : "selected"}
        aria-pressed={known !== "all"}
        aria-label={`Known filter: ${label}`}
        onClick={() => setKnown(next)}
      >
        {label}
      </Button>
    </Tip>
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
  const [loaded] = useChecks.usePath("loaded");
  const [error] = useChecks.usePath("error");
  return (
    <LoadGate loaded={loaded} error={error}>
      <Checks />
    </LoadGate>
  );
}

/** The loaded checks, or where to make a seed when the run has none. */
function Checks() {
  const seeded = useChecks((s) => s.id !== null);
  const [error] = useChecks.usePath("error");
  if (!seeded) return <NoSeed />;
  return (
    <PanelPage
      barClassName="gap-x-4"
      bar={
        <>
          <FilterPicker />
          <KnownToggle />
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
