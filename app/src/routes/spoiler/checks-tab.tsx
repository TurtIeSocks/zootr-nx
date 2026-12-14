import { use, useMemo } from "react";
import type { Spot } from "@/bindings";
import { DataTable } from "@/components/data-table";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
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
        <div className="min-h-0 flex-1 overflow-auto border-line border-t">
          <ChecksTable />
          <Impossible />
          <Unprovable />
        </div>
      </div>
    </RuleTexts>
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

/** The checks the search leaves, a row each. */
function ChecksTable() {
  const query = useUi((s) => s.spoiler.query);

  const { spoiler } = useSpoiler();

  return (
    <DataTable
      inset={5}
      headClassName="sticky top-0 bg-surface-raised"
      head={
        <>
          <th>Area</th>
          <th>Chest</th>
          <th>Holds</th>
          <th>Round</th>
          <th>
            <span className="sr-only">Way of the Hero</span>
          </th>
          <th>Rule</th>
        </>
      }
    >
      {foundChecks(spoiler.spots, query).map((s) => (
        <CheckRow key={s.hash} spot={s} />
      ))}
    </DataTable>
  );
}

/** Props for {@link CheckRow}. */
interface CheckRowProps {
  spot: Spot;
}

/** One check: where, what it holds, its round and its rule. Marked while
 * it's the picked one. */
function CheckRow({ spot: s }: CheckRowProps) {
  const picked = useSpoiler().picked;

  return (
    <tr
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
