import { use, useMemo, useState } from "react";
import { type TableComponents, TableVirtuoso } from "react-virtuoso";
import type { Spot } from "@/bindings";
import { SearchInput } from "@/components/search-input";
import { tableClass } from "@/components/styles";
import { Tip } from "@/components/tip";
import type { TrProps } from "@/features/check-info";
import { areaOf, itemOf, placeOf, rule, ruleText } from "@/lib/spoiler/rows";
import { cn } from "@/lib/utils";
import { foundChecks } from "@/routes/spoiler/found-checks";
import { GivenAtStart } from "@/routes/spoiler/given-at-start";
import { HeroStar } from "@/routes/spoiler/hero-star";
import { PickButton } from "@/routes/spoiler/pick-button";
import { RuleTexts } from "@/routes/spoiler/rule-texts";
import { useSpoiler } from "@/routes/spoiler/spoiler-context";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** Every check and what it holds, searchable, then the checks left vanilla
 * as impossible and those that hold filler until logic can show a way in. */
export function ChecksTab() {
  const {
    spoiler: { spots, start },
  } = useSpoiler();

  // Each check's rule, worked out once a spoiler rather than a keystroke.
  const texts = useMemo(
    () =>
      new Map(
        spots.map((s) => [s.hash, ruleText(rule(s, spots, start.items))]),
      ),
    [spots, start],
  );

  return (
    <RuleTexts value={texts}>
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="flex items-center gap-4 px-5 py-2">
          <ChecksSearch />
          <CheckCount />
        </div>
        <ChecksScroll />
      </div>
    </RuleTexts>
  );
}

/** The box the table and the sections below it scroll in together. */
function ChecksScroll() {
  const [box, setBox] = useState<HTMLElement | null>(null);

  return (
    <div
      ref={setBox}
      className="min-h-0 flex-1 overflow-auto border-line border-t"
    >
      {box && <ChecksTable box={box} />}
      <Impossible />
      <Unprovable />
    </div>
  );
}

/** The box that filters the checks. Subscribes to the query. */
function ChecksSearch() {
  const [query, setQuery] = useUi.usePath("spoiler.query");

  return (
    <SearchInput
      autoFocus
      label="Search areas and items"
      boxClassName="flex-1"
      value={query}
      onChange={setQuery}
    />
  );
}

/** How many of the checks the search leaves. */
function CheckCount() {
  const query = useUi((s) => s.spoiler.query);

  const { spoiler } = useSpoiler();

  const shown = foundChecks(spoiler.spots, query);

  return (
    <span className="text-[13px] text-ink-muted">
      {shown.length} of {spoiler.spots.length} checks
    </span>
  );
}

/** The checks the search leaves, a row each, drawing only those in view:
 * a full-shuffle seed holds near two thousand. The list scrolls in `box`,
 * which the sections below it share. */
function ChecksTable({ box }: { box: HTMLElement }) {
  const query = useUi((s) => s.spoiler.query);

  const { spoiler } = useSpoiler();

  return (
    <TableVirtuoso
      customScrollParent={box}
      data={foundChecks(spoiler.spots, query)}
      computeItemKey={(_, s) => s.hash}
      components={COMPONENTS}
      fixedHeaderContent={Columns}
      itemContent={() => null}
      increaseViewportBy={400}
    />
  );
}

/** The list's own parts: its table looks like every other, and each row is
 * drawn whole, the list's cells ignored. */
const COMPONENTS: TableComponents<Spot> = {
  Table: (props) => (
    <table
      {...props}
      className={cn(
        tableClass,
        "[&_td]:h-8.5 [&_td]:border-line [&_td]:border-b [&_td]:px-3 [&_td]:first:pl-5",
      )}
    />
  ),
  TableRow: ({ item, children: _, context: _context, ...tr }) => (
    <CheckRow spot={item} {...tr} />
  ),
};

/** The columns' names, pinned over the rows by the list. */
function Columns() {
  return (
    <tr className="bg-surface-raised text-left text-ink-faint text-xs [&>th]:border-line [&>th]:border-b [&>th]:px-3 [&>th]:py-2 [&>th]:font-medium [&>th]:first:pl-5">
      <th>Area</th>
      <th>Chest</th>
      <th>Holds</th>
      <th>Round</th>
      <th>
        <span className="sr-only">Way of the Hero</span>
      </th>
      <th>Rule</th>
    </tr>
  );
}

/** Props for {@link CheckRow}. */
interface CheckRowProps {
  spot: Spot;
}

/** One check: where, what it holds, its round and its rule. Marked while
 * it's the picked one. */
function CheckRow({ spot: s, ...tr }: CheckRowProps & TrProps) {
  const picked = useSpoiler().picked;

  return (
    <tr
      {...tr}
      className={cn(
        "hover:bg-surface-hover",
        picked === s.hash && "bg-primary-soft",
      )}
    >
      <td>{areaOf(s)}</td>
      <PlaceCell spot={s} />
      <td className="font-medium">
        {itemOf(s)}
        {s.given && <GivenAtStart />}
      </td>
      <td className="text-ink-muted tabular-nums">{s.round}</td>
      <td>{s.hero && <HeroStar />}</td>
      <RuleCell spot={s} />
    </tr>
  );
}

/** A check's name, picking it. With dev tools on, hovering gives its hash. */
function PlaceCell({ spot: s }: CheckRowProps) {
  const devTools = useDevTools();

  return (
    <Tip tip={devTools && `${s.holder} ${s.hash}`}>
      <td>
        <PickButton
          hash={s.hash}
          className="text-left text-ink-muted hover:text-ink"
        >
          {placeOf(s)}
        </PickButton>
      </td>
    </Tip>
  );
}

/** A check's rule in words, whole on hover. */
function RuleCell({ spot: s }: CheckRowProps) {
  const text = use(RuleTexts).get(s.hash);

  return (
    <Tip tip={text}>
      <td className="max-w-80 truncate text-ink-muted">{text}</td>
    </Tip>
  );
}

/** The checks left vanilla because they can't be reached on this seed. */
function Impossible() {
  const { spoiler } = useSpoiler();

  const impossible = spoiler.spots.filter((s) => s.impossible);

  if (impossible.length === 0) return null;

  return (
    <section className="px-5 py-4 text-[13px]">
      <h3 className="mb-1 font-semibold">
        Left vanilla: impossible on this seed
      </h3>
      <ul className="text-ink-muted">
        {impossible.map((s) => (
          <li key={s.hash}>{`${areaOf(s)}: ${placeOf(s)}`}</li>
        ))}
      </ul>
    </section>
  );
}

/** The checks that hold filler until logic can show a way in. */
function Unprovable() {
  const { spoiler } = useSpoiler();

  if (spoiler.unprovable.length === 0) return null;

  return (
    <section className="px-5 py-4 text-[13px]">
      <h3 className="mb-1 font-semibold">
        Filler only, until logic can show a way in
      </h3>
      <ul className="text-ink-muted">
        {spoiler.unprovable.map((u) => (
          <li key={u}>{u}</li>
        ))}
      </ul>
    </section>
  );
}
