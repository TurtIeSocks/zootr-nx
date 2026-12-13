import {
  ArrowLeft,
  ArrowRight,
  ChevronRight,
  ChevronsDownUp,
  ChevronsUpDown,
} from "lucide-react";
import { memo, useCallback, useMemo, useState } from "react";
import { CardHeader, CardNote } from "@/components/card";
import { DumpError } from "@/components/needs-dump";
import { PageHeader } from "@/components/page-header";
import { SearchInput } from "@/components/search-input";
import { Button } from "@/components/ui/button";
import type { Listed } from "@/lib/exclude";
import { byArea, exclude, filtered, include, listable } from "@/lib/exclude";
import { count } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { useSaveNow } from "@/lib/use-save-config";
import { cn } from "@/lib/utils";
import { PaneResetButton } from "@/routes/settings/reset-button";
import { usePlandoOptions } from "@/routes/settings/use-plando-options";
import { useDraft } from "@/stores/draft";

/** The pins aren't this pane's: reading the options again when they change
 * would only redraw a list that stays the same. */
const NO_PINS = {};

/** The locations the next seed leaves to filler: the checks the draft's
 * settings deal, in two columns, Included and Excluded. */
export function LocationsPane() {
  return (
    <RequestProvider>
      <PageHeader
        title="Locations"
        description="Pick checks that only ever hold filler."
        actions={<PaneResetButton pane="locations" />}
      />
      <Draft />
    </RequestProvider>
  );
}

/** The checks the draft's settings let the list hold, with the filter and
 * which areas are open. Each column reads the list itself. */
function Draft() {
  const { options, error, loading } = usePlandoOptions(NO_PINS);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const checks = useMemo(() => listable(options?.checks ?? []), [options]);
  const shown = useMemo(() => filtered(checks, query), [checks, query]);
  const areas = useMemo(() => byArea(checks).map((a) => a.area), [checks]);
  const everyOpen = areas.length > 0 && areas.every((a) => open.has(a));
  const toggle = useCallback(
    (area: string) =>
      setOpen((was) => {
        const next = new Set(was);
        if (!next.delete(area)) next.add(area);
        return next;
      }),
    [],
  );
  const reading = loading && !options;
  return (
    <>
      <DumpError error={error ?? options?.error ?? undefined} />
      <div className="flex items-center gap-2 px-1">
        <SearchInput
          label="Filter checks"
          placeholder="Filter by area or check"
          value={query}
          onChange={setQuery}
          boxClassName="flex-1"
        />
        <Button
          variant="secondary"
          disabled={areas.length === 0}
          onClick={() => setOpen(everyOpen ? new Set() : new Set(areas))}
        >
          {everyOpen ? <ChevronsDownUp /> : <ChevronsUpDown />}
          {everyOpen ? "Collapse all" : "Open all"}
        </Button>
      </div>
      <div className="grid grid-cols-2 gap-4">
        {(["exclude", "include"] as const).map((move) => (
          <Column
            key={move}
            move={move}
            shown={shown}
            open={open}
            searching={query.trim() !== ""}
            onToggle={toggle}
            reading={reading}
          />
        ))}
      </div>
      <Resting checks={checks} />
    </>
  );
}

/** Says how many listed names the settings don't deal, or no check has:
 * kept on the list, and ignored. */
function Resting({ checks }: { checks: Listed[] }) {
  const listed = useDraft((s) => s.config.exclude);
  const resting = useMemo(() => {
    const dealt = new Set(checks.map((c) => c.name));
    return listed.filter((n) => !dealt.has(n)).length;
  }, [checks, listed]);
  return (
    resting > 0 && (
      <p className="px-1 text-ink-muted text-xs">
        {count(resting, "excluded check")} {resting === 1 ? "isn't" : "aren't"}{" "}
        dealt with these settings. {resting === 1 ? "It stays" : "They stay"} on
        the list, and count again once a setting deals{" "}
        {resting === 1 ? "it" : "them"}.
      </p>
    )
  );
}

/** Which way a button moves a check: `exclude` sends it from the Included
 * column to the Excluded one, `include` the way back. The column is the
 * one the check leaves. */
type Move = "exclude" | "include";

/** What each move does to the list, how its buttons read and which way its
 * arrow points. */
const MOVES = {
  exclude: {
    change: exclude,
    verb: "Exclude",
    title: "Included",
    note: "Shuffled like any check",
    Arrow: ArrowRight,
  },
  include: {
    change: include,
    verb: "Include",
    title: "Excluded",
    note: "Hold filler only",
    Arrow: ArrowLeft,
  },
} as const;

/** Props for {@link Column}. */
interface ColumnProps {
  move: Move;
  /** Every check the filter shows, in both columns. */
  shown: Listed[];
  open: ReadonlySet<string>;
  /** A filter is typed: every area with a match is open. */
  searching: boolean;
  onToggle: (area: string) => void;
  reading: boolean;
}

/** One column: the filtered checks on its side of the draft's list as a
 * tree by area, with a button to move every check it shows. It keeps the
 * tree's structure only, each area and row draws itself. */
function Column({
  move,
  shown,
  open,
  searching,
  onToggle,
  reading,
}: ColumnProps) {
  const save = useSaveNow();
  const listed = useDraft((s) => s.config.exclude);
  const { change, verb, title, note } = MOVES[move];
  const checks = useMemo(() => {
    const names = new Set(listed);
    return shown.filter((c) => names.has(c.name) === (move === "include"));
  }, [shown, listed, move]);
  const areas = useMemo(() => byArea(checks), [checks]);
  return (
    <section className="rounded-lg border border-line bg-surface shadow-xs">
      <CardHeader
        title={title}
        meta={count(checks.length, "check")}
        action={
          <Button
            size="sm"
            variant="secondary"
            disabled={checks.length === 0}
            onClick={() => save(change(checks.map((c) => c.name)))}
          >
            {verb} Visible
          </Button>
        }
      />
      {checks.length === 0 ? (
        <CardNote>
          {reading ? "Reading the game…" : `Nothing here. ${note}`}
        </CardNote>
      ) : (
        <ul aria-label={title} className="max-h-[60vh] overflow-y-auto pb-2">
          {areas.map(({ area, checks }) => (
            <Area
              key={area}
              area={area}
              move={move}
              checks={checks}
              shown={searching || open.has(area)}
              searching={searching}
              onToggle={onToggle}
            />
          ))}
        </ul>
      )}
    </section>
  );
}

/** Props for {@link Area}. */
interface AreaProps {
  area: string;
  move: Move;
  /** The area's checks on this column's side. */
  checks: Listed[];
  /** Its rows show. */
  shown: boolean;
  searching: boolean;
  onToggle: (area: string) => void;
}

/** One area of a column: its header and, when open, its rows. Draws again
 * only when its own checks, or whether it's open, change. */
const Area = memo(function Area({
  area,
  move,
  checks,
  shown,
  searching,
  onToggle,
}: AreaProps) {
  return (
    <li>
      <button
        type="button"
        aria-expanded={shown}
        disabled={searching}
        onClick={() => onToggle(area)}
        className="flex w-full cursor-pointer items-center gap-1.5 px-3 py-1 text-left font-medium text-[13px] hover:bg-surface-hover"
      >
        <ChevronRight
          className={cn(
            "size-3.5 shrink-0 text-ink-faint transition-transform",
            shown && "rotate-90",
          )}
        />
        <span className="min-w-0 flex-1 truncate">{area}</span>
        <span className="text-ink-faint text-xs tabular-nums">
          {checks.length}
        </span>
      </button>
      {shown && (
        <ul>
          {checks.map((c) => (
            <Row key={c.name} name={c.name} place={c.place} move={move} />
          ))}
        </ul>
      )}
    </li>
  );
}, sameArea);

/** Whether an area would draw what it drew: the checks compare by
 * identity, which `shown` keeps while the options and the filter hold. */
function sameArea(was: AreaProps, now: AreaProps) {
  return (
    was.area === now.area &&
    was.move === now.move &&
    was.shown === now.shown &&
    was.searching === now.searching &&
    was.onToggle === now.onToggle &&
    was.checks.length === now.checks.length &&
    was.checks.every((c, i) => c === now.checks[i])
  );
}

/** Props for {@link Row}. */
interface RowProps {
  name: string;
  place: string;
  move: Move;
}

/** One check's row: a click anywhere on it moves it to the other column. */
const Row = memo(function Row({ name, place, move }: RowProps) {
  const save = useSaveNow();
  const { change, verb, Arrow } = MOVES[move];
  return (
    <li>
      <button
        type="button"
        aria-label={`${verb} ${name}`}
        onClick={() => save(change([name]))}
        className="group flex w-full cursor-pointer items-center gap-1 py-1 pr-2 pl-8 text-left text-[13px] hover:bg-surface-hover"
      >
        <span className="min-w-0 flex-1 truncate">{place}</span>
        <Arrow className="size-3.5 shrink-0 text-ink-faint group-hover:text-ink" />
      </button>
    </li>
  );
});
