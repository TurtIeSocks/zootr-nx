import { useEffect, useMemo, useRef } from "react";
import {
  GroupedTableVirtuoso,
  type GroupedTableVirtuosoHandle,
  type TableComponents,
} from "react-virtuoso";
import { tableClass } from "@/components/styles";
import type { TrProps } from "@/features/check-info";
import { ElsewhereRow, StoneRow } from "@/features/check-info";
import { listScrolls } from "@/lib/checks/reveal-check";
import { cn } from "@/lib/utils";
import { CheckRow } from "@/routes/checks/check-row";
import { EntranceRow } from "@/routes/checks/entrance-row";
import { type Shown, useFolded } from "@/routes/checks/folds";
import { SectionHeading } from "@/routes/checks/section-heading";
import type { Item } from "@/routes/checks/sections";
import { useNearestPoll } from "@/routes/checks/use-nearest-poll";
import { useSections } from "@/routes/checks/use-sections";

/** The checks page's rows, drawing only those in view: a seed holds near
 * two thousand, and drawing every one took the page a few hundred
 * milliseconds each time it opened. */
export function CheckList() {
  const shown = useFolded(useSections());
  const handle = useRef<GroupedTableVirtuosoHandle>(null);
  const pointed = useRef(false);
  useNearestPoll(pointed);

  const list = useMemo(() => listed(shown), [shown]);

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
        return (
          s && (
            <SectionHeading
              section={s.section}
              first={index === 0}
              fold={s.fold}
            />
          )
        );
      }}
      itemContent={() => null}
      increaseViewportBy={400}
    />
  );
}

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

/** What the list's rows read: each row's item, and every key in the list's
 * order, headings included, which is how the list counts. */
interface Listed {
  items: Item[];
  keys: string[];
  counts: number[];
}

/** The rows of `shown`, in the list's terms. */
function listed(shown: Shown[]): Listed {
  const items = shown.flatMap((s) => s.items);
  const keys = shown.flatMap((s) => [s.section.key, ...s.items.map(keyOf)]);
  return { items, keys, counts: shown.map((s) => s.items.length) };
}

/** One row, by its kind, with the list's `tr` on it. A call and not a
 * component: each kind's row holds its own memo, so nothing here draws
 * on its own. */
function rowOf(item: Item, tr: TrProps) {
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
    return item ? rowOf(item, tr) : null;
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
