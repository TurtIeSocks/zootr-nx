import { useEffect } from "react";
import { commands, type DevSets } from "@/bindings";
import { InlineError } from "@/components/callout";
import { seedName, unkey } from "@/features/map-view/seed-name";
import { SummedMore } from "@/features/map-view/summed-more";
import { SummedSets } from "@/features/map-view/summed-sets";
import { call } from "@/lib/api";
import { useLoad } from "@/lib/use-load";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";

/** Reads a check's sets, by `hash@version@seed`: new logic, or another
 * run's seed, reads them again. */
const loadSets = async (key: string): Promise<DevSets> => {
  const [hash, seed] = unkey(key);
  return call(commands.devCheckSets(hash, seed));
};

/** Step 5: the item sets that get the check, area, room and check
 * together, cheapest first, and whether the run's seed has it in logic.
 * Searched when the card opens. */
export function SummedUp({ hash, version }: { hash: string; version: number }) {
  const seed = useChecks((s) => s.id);

  const loaded = useLoad(loadSets, `${hash}@${version}@${seed}`);

  // Every set shows again only for the next card.
  useEffect(() => () => useShell.setPath("pages.summedUp.all", undefined), []);

  if (loaded.status === "loading")
    return <p className="text-ink-faint text-xs">Summing up…</p>;

  if (loaded.status === "error")
    return <InlineError error={loaded.error} className="mt-1" />;

  const sets = loaded.data;
  const free = sets.sets.length === 1 && sets.sets[0]?.length === 0;

  return (
    <div>
      <Status sets={sets} />
      {!sets.dealt && (
        <p className="text-ink-faint text-xs">
          {sets.seed
            ? `${seedName(sets.seed)} doesn't deal it: no sets.`
            : "Not dealt, even with every shuffle on: no sets."}
        </p>
      )}
      {sets.dealt && sets.sets.length === 0 && (
        <p className="text-ink-faint text-xs">No items get it.</p>
      )}
      {free && (
        <p className="text-ink-muted text-xs">
          Nothing: what Link starts with gets it.
        </p>
      )}
      {!free && sets.sets.length > 0 && <SummedSets sets={sets.sets} />}
      <SummedMore sets={sets} />
      <p className="mt-1 text-[11px] text-ink-faint">
        The cheapest sets the search found, not a proven minimum.{" "}
        {sets.seed
          ? `For ${seedName(sets.seed)}'s settings.`
          : "For a seed with every shuffle on."}
      </p>
    </div>
  );
}

/** Whether the run's seed has the check in logic. */
function Status({ sets }: { sets: DevSets }) {
  if (!sets.seed || sets.in_logic == null || !sets.dealt) return null;

  const said = sets.in_logic ? "In logic" : "Out of logic";

  return (
    <p className="mt-1 text-xs">
      <span className="text-ink-faint">Status: </span>
      <span className="font-medium text-ink">{said}</span>
      <span className="text-ink-faint"> on {seedName(sets.seed)}</span>
    </p>
  );
}
