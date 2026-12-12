import { ChevronsDownUp, ChevronsUpDown } from "lucide-react";
import {
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useMemo,
  useRef,
} from "react";
import {
  GroupedTableVirtuoso,
  type GroupedTableVirtuosoHandle,
  type TableComponents,
} from "react-virtuoso";
import {
  commands,
  type DoorRow,
  type Elsewhere,
  type Nearby,
  type Row,
  type Stone,
} from "@/bindings";
import { CheckRow } from "@/checks/check-row";
import { KINDS } from "@/checks/doors";
import { EntranceRow } from "@/checks/entrance-rows";
import {
  type Foldable,
  type Folds,
  folded,
  isFolded,
  useSearchFolds,
} from "@/checks/folds";
import { AreaPills, ElsewhereRow, StoneRow } from "@/checks/hint-rows";
import { byNearest, stirred, useNearby, ways } from "@/checks/nearby";
import { listScrolls } from "@/checks/reveal-check";
import { type Area, areas, type Filter } from "@/checks/rows";
import { type AreaHint, stoneText, unfoundFirst } from "@/checks/stones";
import { AreaHeading, type Fold, type TrProps } from "@/checks/table";
import { tableClass } from "@/components/styles";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";
import { trackedRun, usePlayingNow } from "@/stores/tracked";
import { useUi } from "@/stores/ui";

/** One row of the list, of whichever kind. */
type Item =
  | { kind: "check"; row: Row }
  | { kind: "door"; door: DoorRow }
  | { kind: "stone"; stone: Stone }
  | { kind: "elsewhere"; row: Elsewhere };

/** A heading and the rows under it, which it folds away. */
interface Section extends Foldable {
  /** An area's checks, which Option-click folds together and a search
   * opens. */
  area: boolean;
  /** Its heading cell, with no top border when it leads the list, and
   * its fold when it offers one. */
  heading: (first: boolean, fold?: Fold) => ReactNode;
  items: Item[];
}

/** What the list's rows read: each row's item, and every key in the list's
 * order, headings included, which is how the list counts. */
interface Listed {
  items: Item[];
  keys: string[];
  counts: number[];
}

/** The border between one heading's rows and the next heading. */
const between = (first: boolean) => cn(!first && "border-line-strong border-t");

/** An area with no read hints at it. */
const NO_HINTS: AreaHint[] = [];

/** The read stones' hints at `area`. The store keeps an area's list while
 * its hints read the same, so this redraws only when one changes. */
function AreaHints({ area }: { area: string }) {
  const hints = useChecks((s) => s.areaHints[area] ?? NO_HINTS);
  return <AreaPills hints={hints} />;
}

/** The shuffled doors, a section per kind. None when none shuffle. */
const doorSections = (doors: DoorRow[]): Section[] =>
  KINDS.flatMap(([kind, name]) => {
    const of = doors.filter((d) => d.kind === kind);
    if (of.length === 0) return [];
    const found = of.filter((d) => d.found).length;
    return [
      {
        key: `doors ${kind}`,
        byDefault: false,
        area: false,
        heading: (first, fold) => (
          <AreaHeading
            name={name}
            fold={fold}
            done={found}
            total={of.length}
            className={between(first)}
          />
        ),
        items: of.map((door) => ({ kind: "door", door })),
      },
    ];
  });

/** What a filter keeps of the stones and Link's items elsewhere, by
 * whether each is done (read, found): Remaining what isn't, Have what is.
 * Neither has a logic status or a mark, so Available and Marked keep
 * none. */
const keepsDone = (filter: Filter) => (done: boolean) =>
  filter === "all" ||
  (filter === "remaining" && !done) ||
  (filter === "have" && done);

/** Whether any of `fields` holds the search. */
const matches = (query: string, ...fields: string[]) => {
  const q = query.trim().toLowerCase();
  return fields.some((f) => f.toLowerCase().includes(q));
};

/** The gossip stones the filter and search keep, by where each stands,
 * folded until opened. None in a seed without stone hints, or when none
 * are kept. */
const stoneSection = (
  stones: Stone[],
  filter: Filter,
  query: string,
): Section[] => {
  const keep = keepsDone(filter);
  const kept = stones
    .filter((s) => keep(s.read))
    .filter((s) => matches(query, s.map, s.hint ? stoneText(s.hint) : ""))
    .sort((a, b) => a.map.localeCompare(b.map));
  if (kept.length === 0) return [];
  const read = stones.filter((s) => s.read).length;
  return [
    {
      key: "stones",
      byDefault: true,
      area: false,
      heading: (first, fold) => (
        <AreaHeading
          name="Gossip stones"
          done={read}
          total={stones.length}
          fold={fold}
          className={between(first)}
        />
      ),
      items: kept.map((stone) => ({ kind: "stone", stone })),
    },
  ];
};

/** The room's hints at Link's items in other worlds the filter and search
 * keep. None until there are any, or when none are kept. */
const elsewhereSection = (
  elsewhere: Elsewhere[],
  filter: Filter,
  query: string,
): Section[] => {
  const keep = keepsDone(filter);
  const kept = elsewhere
    .filter((e) => keep(e.found))
    .filter((e) => matches(query, e.item, e.player, e.location));
  if (kept.length === 0) return [];
  const found = elsewhere.filter((e) => e.found).length;
  return [
    {
      key: "elsewhere",
      byDefault: false,
      area: false,
      heading: (first, fold) => (
        <AreaHeading
          name="Your items elsewhere"
          done={found}
          total={elsewhere.length}
          fold={fold}
          className={between(first)}
        />
      ),
      items: unfoundFirst(kept).map((row) => ({ kind: "elsewhere", row })),
    },
  ];
};

/** An area's heading, with its count and the read stones' hints at it,
 * over its checks. */
const areaSection = (area: Area): Section => ({
  key: `area ${area.name}`,
  byDefault: false,
  area: true,
  heading: (first, fold) => (
    <AreaHeading
      name={area.name}
      fold={fold}
      done={area.done}
      total={area.total}
      inLogic={area.inLogic}
      className={between(first)}
    >
      <AreaHints area={area.name} />
    </AreaHeading>
  ),
  items: area.rows.map((row) => ({ kind: "check", row })),
});

/** A row's key, kept across filters so a row keeps its own request. */
const keyOf = (item: Item): string => {
  switch (item.kind) {
    case "check":
      return `check ${item.row.spot.hash}`;
    case "door":
      return `door ${item.door.id}`;
    case "stone":
      return `stone ${item.stone.name}`;
    case "elsewhere":
      return `elsewhere ${item.row.player} ${item.row.location}`;
  }
};

/** What the list's sections are drawn from, in the checks store. */
interface ListedFrom {
  rows: Row[];
  doors: DoorRow[];
  stones: Stone[];
  elsewhere: Elsewhere[];
}

/** Every section the list shows, for these checks, search, filter and
 * nearest answer. */
function sectionsOf(
  { rows, doors, stones, elsewhere }: ListedFrom,
  query: string,
  filter: Filter,
  nearby: Nearby | null,
): Section[] {
  const shown = areas(rows, query, filter);
  return [
    ...doorSections(doors),
    ...stoneSection(stones, filter, query),
    ...elsewhereSection(elsewhere, filter, query),
    ...(nearby ? byNearest(shown, nearby.checks) : shown).map(areaSection),
  ];
}

/** Every section the list shows: the shuffled doors, the stones and Link's
 * items elsewhere, then the shown checks by area. */
function useSections(): Section[] {
  const [rows] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const [stones] = useChecks.usePath("stones");
  const [elsewhere] = useChecks.usePath("elsewhere");
  const [query] = useUi.usePath("checks.query");
  const [filter] = useUi.usePath("checks.filter");
  const nearby = useNearby((s) => s.nearby);
  return useMemo(
    () => sectionsOf({ rows, doors, stones, elsewhere }, query, filter, nearby),
    [rows, doors, stones, elsewhere, query, filter, nearby],
  );
}

/** The sections the list shows right now, for a handler: reads the stores
 * when it's called, so what only a click needs isn't subscribed to. */
const sectionsNow = () =>
  sectionsOf(
    useChecks.getState(),
    useUi.getPath("checks.query"),
    useUi.getPath("checks.filter"),
    useNearby.getState().nearby,
  );

/** A section as the list shows it: its rows gone while folded, and its
 * fold to offer. */
interface Shown {
  section: Section;
  items: Item[];
  fold?: Fold;
}

/** `sections` folded by the kept folds, each heading able to change
 * them. While a search is typed, areas fold by the search's own folds
 * (see {@link foldsOf}), all open to start. */
function useFolded(sections: Section[]): Shown[] {
  const folds = useFolds();
  return useMemo(() => {
    const areaSections = sections.filter((s) => s.area);
    return sections.map((section) => {
      const shut = isFolded(folds(section), section);
      const onFold = (every: boolean) =>
        setFolds(every && section.area ? areaSections : [section], !shut);
      return {
        section,
        items: shut ? [] : section.items,
        fold: { folded: shut, onFold },
      };
    });
  }, [sections, folds]);
}

/** A section's key and default fold, and whether it's an area. */
type FoldsIn = Foldable & { area: boolean };

/** Which folds `section` goes by: the kept folds, or while a search is
 * typed the search's own for areas, so a fold made to look through
 * matches never hides an area once the search clears. */
const foldsOf = (
  section: FoldsIn,
  searching: boolean,
  kept: Folds,
  searched: Folds,
) => (searching && section.area ? searched : kept);

/** Every section's folds, read as the list draws: by the kept folds, or
 * while a search is typed the search's own for areas. */
function useFolds() {
  const [kept] = useUi.usePath("checks.folds");
  const [query] = useUi.usePath("checks.query");
  const searching = query.trim() !== "";
  const searched = useSearchFolds((s) => s.folds);
  useEffect(() => {
    if (!searching) useSearchFolds.setState({ folds: {} });
  }, [searching]);
  return useCallback(
    (s: FoldsIn) => foldsOf(s, searching, kept, searched),
    [kept, searching, searched],
  );
}

/** Sets each of `sections` to fold `to` in whichever folds it goes by.
 * Reads the stores as it's called: a click needs no subscription. */
function setFolds(sections: FoldsIn[], to: boolean) {
  const searching = useUi.getPath("checks.query").trim() !== "";
  const kept = useUi.getPath("checks.folds");
  const searched = useSearchFolds.getState().folds;
  // In a search every area starts open, whatever it keeps.
  const open = (s: FoldsIn) => ({ ...s, byDefault: false });
  const inSearch = (s: FoldsIn) => searching && s.area;
  const shown = sections.filter(inSearch).map(open);
  if (shown.length)
    useSearchFolds.setState({ folds: folded(searched, shown, to) });
  const rest = sections.filter((s) => !inSearch(s));
  if (rest.length) useUi.setPath("checks.folds", folded(kept, rest, to));
}

/** Expand all and Collapse all, over every section the list shows. */
export function FoldAll() {
  return (
    <span className="flex">
      <Tip tip="Expand all">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Expand all"
          onClick={() => setFolds(sectionsNow(), false)}
        >
          <ChevronsUpDown />
        </Button>
      </Tip>
      <Tip tip="Collapse all">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Collapse all"
          onClick={() => setFolds(sectionsNow(), true)}
        >
          <ChevronsDownUp />
        </Button>
      </Tip>
    </span>
  );
}

/** The rows of `shown`, in the list's terms. */
function listed(shown: Shown[]): Listed {
  const items = shown.flatMap((s) => s.items);
  const keys = shown.flatMap((s) => [s.section.key, ...s.items.map(keyOf)]);
  return { items, keys, counts: shown.map((s) => s.items.length) };
}

/** One row, drawn by its kind, with the list's `tr` on it. */
function ItemRow({ item, ...tr }: { item: Item } & TrProps) {
  switch (item.kind) {
    case "check":
      return <CheckRow row={item.row} {...tr} />;
    case "door":
      return <EntranceRow door={item.door} {...tr} />;
    case "stone":
      return <StoneRow stone={item.stone} {...tr} />;
    case "elsewhere":
      return <ElsewhereRow row={item.row} {...tr} />;
  }
}

/** The list's own parts: its table looks like every other, with fixed
 * columns, and each row is drawn whole by its kind, the list's cells
 * ignored. */
const COMPONENTS: TableComponents<unknown, Listed> = {
  Table: ({ context: _, ...props }) => (
    <table {...props} className={cn(tableClass, "table-fixed")} />
  ),
  TableRow: ({ context, children: _, item: _item, ...tr }) => {
    const item = context?.items[Number(tr["data-item-index"])];
    return item ? <ItemRow item={item} {...tr} /> : null;
  },
};

/** The columns' names, pinned over the rows by the list. The headings pin
 * just below. Their widths are the columns': sized by the rows instead, a
 * column would shift as rows scroll in and out of view. */
function Columns() {
  const head = "h-8 border-line border-b bg-surface px-3";
  return (
    <tr className="text-left font-medium text-ink-muted text-xs">
      <th className={cn(head, "w-10 pr-0")}>
        <span className="sr-only">Done</span>
      </th>
      <th className={cn(head, "w-[36%]")}>Name</th>
      <th className={cn(head, "w-[30%]")}>Contents</th>
      <th className={head}>Note</th>
      <th className={cn(head, "w-12 @4xl:w-36")}>
        <span className="sr-only">Actions</span>
      </th>
    </tr>
  );
}

/** A row's menu or its text dialog, open: Nearest holds its order. */
const OPEN = '[role="menu"], [role="dialog"]';

/** How often Nearest asks where Link is, in ms. */
const POLL = 1000;

/** While Nearest shows and the run plays, asks every second how near each
 * check is, keeping the answer in {@link useNearby} once Link has gone far
 * enough to sort again. While `held` (the pointer on the list, a menu or
 * dialog open) a new order waits, so rows never jump under the cursor.
 * Otherwise there's no answer, and the list goes by area. */
function useNearestPoll(held: RefObject<boolean>) {
  const [sort] = useUi.usePath("checks.sort");
  const on = usePlayingNow() && sort === "near";
  useEffect(() => {
    const holding = () => held.current || !!document.querySelector(OPEN);
    if (!on) return;
    let live = true;
    let waiting: Nearby | null = null;
    const ask = async () => {
      if (document.hidden) return;
      const doors = ways(useChecks.getState().doors);
      const got = await commands.checksNearby(trackedRun(), doors);
      if (!live || got.status !== "ok") return;
      const was = useNearby.getState().nearby;
      if (stirred(waiting ?? was, got.data)) waiting = got.data;
      if (waiting && (was === null || !holding())) {
        useNearby.setState({ nearby: waiting });
        waiting = null;
      }
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      useNearby.setState({ nearby: null });
    };
  }, [on, held]);
}

/** The checks page's rows, drawing only those in view: a seed holds near
 * two thousand, and drawing every one took the page a few hundred
 * milliseconds each time it opened. */
export function CheckList() {
  const shown = useFolded(useSections());
  const list = useMemo(() => listed(shown), [shown]);
  const handle = useRef<GroupedTableVirtuosoHandle>(null);
  const pointed = useRef(false);
  useNearestPoll(pointed);
  useEffect(
    () =>
      listScrolls((hash) => {
        const index = list.items.findIndex(
          (i) => i.kind === "check" && i.row.spot.hash === hash,
        );
        if (index < 0) return false;
        handle.current?.scrollToIndex({ index, align: "center" });
        return true;
      }),
    [list],
  );
  return (
    <GroupedTableVirtuoso
      ref={handle}
      className="@container relative min-h-0 flex-1"
      onPointerEnter={() => {
        pointed.current = true;
      }}
      onPointerLeave={() => {
        pointed.current = false;
      }}
      context={list}
      groupCounts={list.counts}
      computeItemKey={(index, _, context) => context.keys[index] ?? index}
      components={COMPONENTS}
      fixedHeaderContent={Columns}
      groupContent={(index) => {
        const s = shown[index];
        return s?.section.heading(index === 0, s.fold);
      }}
      itemContent={() => null}
      increaseViewportBy={400}
    />
  );
}
