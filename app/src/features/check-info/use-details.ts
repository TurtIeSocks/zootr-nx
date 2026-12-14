import { useEffect, useState } from "react";
import { commands, type Details, type Row } from "@/bindings";
import { call } from "@/lib/api";
import { useChecks } from "@/stores/checks";

/** What logic says the picked check needs and lacks, asked again
 * whenever its standing changes. */
export function useDetails(row: Row | undefined) {
  const [details, setDetails] = useState<Details | null>(null);

  const hash = row?.spot.hash;

  const id = useChecks((s) => s.id);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new status means new details
  useEffect(() => {
    if (hash == null || id === null) return;
    let live = true;
    call(commands.checksDetails(id, hash)).then(
      (d) => live && setDetails(d),
      () => live && setDetails(null),
    );
    return () => {
      live = false;
    };
  }, [hash, id, row?.status]);

  return details;
}
