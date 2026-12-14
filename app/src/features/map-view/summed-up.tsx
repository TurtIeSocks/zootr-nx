import { useState } from "react";
import { commands, type DevSets, type SetItem } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { seedName, unkey } from "@/features/map-view/seed-name";
import { SHOWN } from "@/features/map-view/summed-shown";
import { call } from "@/lib/api";
import { useLoad } from "@/lib/use-load";
import { useChecks } from "@/stores/checks";

/** Reads a check's sets, by `hash@version@seed`: new logic, or another
 * run's seed, reads them again. */
const loadSets = async (key: string): Promise<DevSets> => {
  const [hash, seed] = unkey(key);
  return call(commands.devCheckSets(hash, seed));
};

/** A set's items, each once with its copies. */
const itemsOf = (set: SetItem[]) =>
  set.map((i) => (i.count > 1 ? `${i.name} ×${i.count}` : i.name));

/** Step 5: the item sets that get the check, area, room and check
 * together, cheapest first, and whether the run's seed has it in logic.
 * Searched when the card opens. */
export function SummedUp({ hash, version }: { hash: string; version: number }) {
  const seed = useChecks((s) => s.id);

  const loaded = useLoad(loadSets, `${hash}@${version}@${seed}`);

  // biome-ignore lint/plugin: the list, its toggle and the note under them all read it, and the toggle writes it, siblings that meet here
  const [all, setAll] = useState(false);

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
      {!free && sets.sets.length > 0 && (
        <ol className="mt-1 list-decimal pl-5 text-xs">
          {(all ? sets.sets : sets.sets.slice(0, SHOWN)).map((set) => {
            const items = itemsOf(set);
            return (
              <li key={items.join(" ")} className="mt-0.5">
                {items.map((item) => (
                  <span
                    key={item}
                    className="font-medium text-ink after:px-1.5 after:font-normal after:text-ink-faint after:content-['·'] last:after:content-none"
                  >
                    {item}
                  </span>
                ))}
              </li>
            );
          })}
        </ol>
      )}
      {sets.sets.length > SHOWN && (
        <GhostButton className="mt-0.5 -ml-2" onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `Show all ${sets.sets.length}`}
        </GhostButton>
      )}
      {sets.capped && (all || sets.sets.length <= SHOWN) && (
        <p className="mt-0.5 text-ink-muted text-xs">
          The search keeps {sets.sets.length} sets a step: there may be more.
        </p>
      )}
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
