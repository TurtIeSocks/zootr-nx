import { useEffect, useState } from "react";
import { commands, type Details, type Row } from "@/bindings";
import { call } from "@/lib/api";
import { useBench } from "@/stores/bench";
import { useChecks } from "@/stores/checks";
import { trackedSource } from "@/stores/tracked";

/** What logic says the picked check needs and lacks, asked again
 * whenever its standing changes. On the Dev map, the bench seed's: its
 * way in and its own rule, asked again on each shuffle. */
export function useDetails(row: Row | undefined) {
  const id = useChecks((s) => s.id);
  const version = useBench((s) => s.version);

  const [details, setDetails] = useState<Details | null>(null);

  const hash = row?.spot.hash;

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new status or shuffle means new details
  useEffect(() => {
    if (hash == null) return;
    const source = trackedSource();
    const ask =
      source === "Bench"
        ? commands.benchDetails(hash)
        : id === null
          ? null
          : commands.checksDetails(source, id, hash);
    if (ask === null) return;
    let live = true;
    call(ask).then(
      (d) => live && setDetails(d),
      () => live && setDetails(null),
    );
    return () => {
      live = false;
    };
  }, [hash, id, row?.status, version]);

  return details;
}
