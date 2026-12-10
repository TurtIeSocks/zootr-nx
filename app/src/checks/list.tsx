import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import {
  GroupedTableVirtuoso,
  type GroupedTableVirtuosoHandle,
  type TableComponents,
} from "react-virtuoso";
import type { DoorRow, Elsewhere, Row, Stone } from "@/bindings";
import { CheckRow } from "@/checks/check-row";
import { KINDS } from "@/checks/doors";
import { EntranceRow } from "@/checks/entrance-rows";
import { AreaPills, ElsewhereRow, StoneRow } from "@/checks/hint-rows";
import { listScrolls } from "@/checks/reveal-check";
import { type Area, areas } from "@/checks/rows";
import { type AreaHint, unfoundFirst } from "@/checks/stones";
import { AreaHeading, SectionHeading, type TrProps } from "@/checks/table";
import { tableClass } from "@/components/styles";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** One row of the list, of whichever kind. */
type Item =
  | { kind: "check"; row: Row }
  | { kind: "door"; door: DoorRow; doors: DoorRow[] }
  | { kind: "stone"; stone: Stone }
  | { kind: "elsewhere"; row: Elsewhere };

/** A heading and the rows under it. */
interface Section {
  key: string;
  /** Its heading cell, with no top border when it leads the list. */
  heading: (first: boolean) => ReactNode;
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
        heading: (first) => (
          <AreaHeading
            name={name}
            done={found}
            total={of.length}
            className={between(first)}
          />
        ),
        items: of.map((door) => ({ kind: "door", door, doors })),
      },
    ];
  });

/** The gossip stones, by where each stands, folded until opened. None in a
 * seed without stone hints. */
const stoneSection = (
  stones: Stone[],
  folded: boolean,
  fold: () => void,
): Section[] => {
  if (stones.length === 0) return [];
  const read = stones.filter((s) => s.read).length;
  const sorted = [...stones].sort((a, b) => a.map.localeCompare(b.map));
  return [
    {
      key: "stones",
      heading: (first) => (
        <SectionHeading
          text={`Gossip stones (${read} of ${stones.length} read)`}
          folded={folded}
          onFold={fold}
          className={between(first)}
        />
      ),
      items: folded ? [] : sorted.map((stone) => ({ kind: "stone", stone })),
    },
  ];
};

/** The room's hints at Link's items in other worlds. None until there are
 * any. */
const elsewhereSection = (elsewhere: Elsewhere[]): Section[] => {
  if (elsewhere.length === 0) return [];
  const found = elsewhere.filter((e) => e.found).length;
  return [
    {
      key: "elsewhere",
      heading: (first) => (
        <SectionHeading
          text={`Your items elsewhere (${found} of ${elsewhere.length} found)`}
          className={between(first)}
        />
      ),
      items: unfoundFirst(elsewhere).map((row) => ({ kind: "elsewhere", row })),
    },
  ];
};

/** An area's heading, with its count and the read stones' hints at it,
 * over its checks. */
const areaSection = (area: Area): Section => ({
  key: `area ${area.name}`,
  heading: (first) => (
    <AreaHeading
      name={area.name}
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

/** Every section the list shows: the shuffled doors, the stones and Link's
 * items elsewhere, then the shown checks by area. */
function useSections(): Section[] {
  const [rows] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const [stones] = useChecks.usePath("stones");
  const [elsewhere] = useChecks.usePath("elsewhere");
  const [query] = useUi.usePath("checks.query");
  const [filter] = useUi.usePath("checks.filter");
  const [stonesFolded, setStonesFolded] = useState(true);
  return useMemo(
    () => [
      ...doorSections(doors),
      ...stoneSection(stones, stonesFolded, () => setStonesFolded((f) => !f)),
      ...elsewhereSection(elsewhere),
      ...areas(rows, query, filter).map(areaSection),
    ],
    [rows, doors, stones, elsewhere, query, filter, stonesFolded],
  );
}

/** The rows of `sections`, in the list's terms. */
function listed(sections: Section[]): Listed {
  const items = sections.flatMap((s) => s.items);
  const keys = sections.flatMap((s) => [s.key, ...s.items.map(keyOf)]);
  return { items, keys, counts: sections.map((s) => s.items.length) };
}

/** One row, drawn by its kind, with the list's `tr` on it. */
function ItemRow({ item, ...tr }: { item: Item } & TrProps) {
  switch (item.kind) {
    case "check":
      return <CheckRow row={item.row} {...tr} />;
    case "door":
      return <EntranceRow door={item.door} doors={item.doors} {...tr} />;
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
      <th className={cn(head, "w-12")}>
        <span className="sr-only">Actions</span>
      </th>
    </tr>
  );
}

/** The checks page's rows, drawing only those in view: a seed holds near
 * two thousand, and drawing every one took the page a few hundred
 * milliseconds each time it opened. */
export function CheckList() {
  const sections = useSections();
  const list = useMemo(() => listed(sections), [sections]);
  const handle = useRef<GroupedTableVirtuosoHandle>(null);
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
      className="relative min-h-0 flex-1"
      context={list}
      groupCounts={list.counts}
      computeItemKey={(index, _, context) => context.keys[index] ?? index}
      components={COMPONENTS}
      fixedHeaderContent={Columns}
      groupContent={(index) => sections[index]?.heading(index === 0)}
      itemContent={() => null}
      increaseViewportBy={400}
    />
  );
}
