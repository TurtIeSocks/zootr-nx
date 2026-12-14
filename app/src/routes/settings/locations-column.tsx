import { ArrowLeft, ArrowRight, ChevronRight } from "lucide-react";
import { memo, use, useMemo } from "react";
import { CardHeader, CardNote } from "@/components/card";
import { Button } from "@/components/ui/button";
import type { Listed } from "@/lib/exclude";
import { byArea, exclude, include } from "@/lib/exclude";
import { count } from "@/lib/format";
import { useSaveNow } from "@/lib/use-save-config";
import { cn } from "@/lib/utils";
import {
  LocationsContext,
  NONE_OPEN,
  ShownContext,
} from "@/routes/settings/locations-context";
import { useDraft } from "@/stores/draft";
import { useShell } from "@/stores/shell";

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

/** Props for {@link LocationsColumn}. */
interface LocationsColumnProps {
  move: Move;
}

/** One column: the filtered checks on its side of the draft's list as a
 * tree by area, with a button to move every check it shows. It keeps the
 * tree's structure only, each area and row draws itself. */
export function LocationsColumn({ move }: LocationsColumnProps) {
  return (
    <section className="rounded-lg border border-line bg-surface shadow-xs">
      <ColumnHeader move={move} />
      <ColumnBody move={move} />
    </section>
  );
}

/** The checks the filter shows on `move`'s side of the draft's list.
 * Subscribes to the list. */
function useChecks(move: Move) {
  const shown = use(ShownContext);
  const listed = useDraft((s) => s.config.exclude);

  return useMemo(() => {
    const names = new Set(listed);
    return shown.filter((c) => names.has(c.name) === (move === "include"));
  }, [shown, listed, move]);
}

/** The column's title and count, and the button that moves every check it
 * shows. Subscribes to the draft's list. */
function ColumnHeader({ move }: LocationsColumnProps) {
  const checks = useChecks(move);

  const save = useSaveNow();

  const { change, verb, title } = MOVES[move];

  return (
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
  );
}

/** The column's tree by area, or why it's empty. Subscribes to the draft's
 * list. */
function ColumnBody({ move }: LocationsColumnProps) {
  const checks = useChecks(move);

  const { reading } = use(LocationsContext);

  const { title, note } = MOVES[move];

  const areas = useMemo(() => byArea(checks), [checks]);

  return checks.length === 0 ? (
    <CardNote>
      {reading ? "Reading the game…" : `Nothing here. ${note}`}
    </CardNote>
  ) : (
    <ul aria-label={title} className="max-h-[60vh] overflow-y-auto pb-2">
      {areas.map(({ area, checks }) => (
        <Area key={area} area={area} move={move} checks={checks} />
      ))}
    </ul>
  );
}

/** Props for {@link Area}. */
interface AreaProps {
  area: string;
  move: Move;
  /** The area's checks on this column's side. */
  checks: Listed[];
}

/** One area of a column: its header and, when open, its rows. Draws again
 * only when its own checks change; its header and rows follow whether it's
 * open themselves. */
const Area = memo(function Area({ area, move, checks }: AreaProps) {
  return (
    <li>
      <AreaToggle area={area} count={checks.length} />
      <AreaRows area={area} move={move} checks={checks} />
    </li>
  );
}, sameArea);

/** Whether `area`'s rows show: it's open, or a filter is typed and every
 * area with a match is. Subscribes to both. */
const useShown = (area: string) =>
  useShell(
    (s) =>
      (s.settings?.locations?.query ?? "").trim() !== "" ||
      (s.settings?.locations?.open ?? NONE_OPEN).has(area),
  );

/** Props for {@link AreaToggle}. */
interface AreaToggleProps {
  area: string;
  /** How many checks it holds on this column's side. */
  count: number;
}

/** An area's header: its name and count, and a click opens or closes it,
 * unless a filter is typed. Subscribes to whether its rows show and
 * whether a filter is typed. */
function AreaToggle({ area, count }: AreaToggleProps) {
  const searching = useShell(
    (s) => (s.settings?.locations?.query ?? "").trim() !== "",
  );

  const shown = useShown(area);

  return (
    <button
      type="button"
      aria-expanded={shown}
      disabled={searching}
      onClick={() => toggle(area)}
      className="flex w-full cursor-pointer items-center gap-1.5 px-3 py-1 text-left font-medium text-[13px] hover:bg-surface-hover"
    >
      <ChevronRight
        className={cn(
          "size-3.5 shrink-0 text-ink-faint transition-transform",
          shown && "rotate-90",
        )}
      />
      <span className="min-w-0 flex-1 truncate">{area}</span>
      <span className="text-ink-faint text-xs tabular-nums">{count}</span>
    </button>
  );
}

/** The rows of an area, while they show. Subscribes to whether they do. */
function AreaRows({ area, move, checks }: AreaProps) {
  const shown = useShown(area);

  return (
    shown && (
      <ul>
        {checks.map((c) => (
          <Row key={c.name} name={c.name} place={c.place} move={move} />
        ))}
      </ul>
    )
  );
}

/** Opens the area, or closes it. */
function toggle(area: string) {
  useShell.setPath("settings.locations.open", (was = NONE_OPEN) => {
    const next = new Set(was);
    if (!next.delete(area)) next.add(area);
    return next;
  });
}

/** Whether an area would draw what it drew: the checks compare by
 * identity, which the shown checks keep while the options and the filter
 * hold. */
function sameArea(was: AreaProps, now: AreaProps) {
  return (
    was.area === now.area &&
    was.move === now.move &&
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
