import { useMemo } from "react";
import { DataTable } from "@/components/data-table";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import {
  areaOf,
  itemOf,
  placeOf,
  rule,
  ruleText,
  search,
} from "@/lib/spoiler/rows";
import { cn } from "@/lib/utils";
import { GivenAtStart, HeroStar } from "@/routes/spoiler/icons";
import { PickButton } from "@/routes/spoiler/pick-button";
import { useSpoiler } from "@/routes/spoiler/spoiler-context";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** Every check and what it holds, searchable, then the checks left vanilla
 * as impossible and those that hold filler until logic can show a way in. */
export function ChecksTab() {
  const devTools = useDevTools();
  const {
    spoiler: { spots, unprovable, start },
    picked,
  } = useSpoiler();
  const [query, setQuery] = useUi.usePath("spoiler.query");
  const shown = search(spots, query);
  const impossible = spots.filter((s) => s.impossible);
  // Each check's rule, worked out once a spoiler rather than a keystroke.
  const texts = useMemo(
    () =>
      new Map(
        spots.map((s) => [s.hash, ruleText(rule(s, spots, start.items))]),
      ),
    [spots, start],
  );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-4 px-5 py-2">
        <SearchInput
          autoFocus
          label="Search areas and items"
          boxClassName="flex-1"
          value={query}
          onChange={setQuery}
        />
        <span className="text-[13px] text-ink-muted">
          {shown.length} of {spots.length} checks
        </span>
      </div>
      <div className="min-h-0 flex-1 overflow-auto border-line border-t">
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
          {shown.map((s) => {
            const text = texts.get(s.hash);
            return (
              <tr
                key={s.hash}
                className={cn(
                  "hover:bg-surface-hover",
                  picked === s.hash && "bg-primary-soft",
                )}
              >
                <td>{areaOf(s)}</td>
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
                <td className="font-medium">
                  {itemOf(s)}
                  {s.given && <GivenAtStart />}
                </td>
                <td className="text-ink-muted tabular-nums">{s.round}</td>
                <td>{s.hero && <HeroStar />}</td>
                <Tip tip={text}>
                  <td className="max-w-80 truncate text-ink-muted">{text}</td>
                </Tip>
              </tr>
            );
          })}
        </DataTable>
        {impossible.length > 0 && (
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
        )}
        {unprovable.length > 0 && (
          <section className="px-5 py-4 text-[13px]">
            <h3 className="mb-1 font-semibold">
              Filler only, until logic can show a way in
            </h3>
            <ul className="text-ink-muted">
              {unprovable.map((u) => (
                <li key={u}>{u}</li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </div>
  );
}
