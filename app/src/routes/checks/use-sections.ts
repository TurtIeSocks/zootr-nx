import { useMemo } from "react";
import { useNearby } from "@/lib/checks/nearby";
import { type Section, sectionsOf } from "@/routes/checks/sections";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** Every section the list shows: the shuffled doors, the stones and Link's
 * items elsewhere, then the shown checks by area. */
export function useSections(): Section[] {
  const rows = useChecks((s) => s.rows);
  const doors = useChecks((s) => s.doors);
  const stones = useChecks((s) => s.stones);
  const elsewhere = useChecks((s) => s.elsewhere);
  const query = useUi((s) => s.checks.query);
  const filter = useUi((s) => s.checks.filter);
  const known = useUi((s) => s.checks.known);
  const nearby = useNearby((s) => s.nearby);

  return useMemo(
    () =>
      sectionsOf(
        { rows, doors, stones, elsewhere },
        query,
        filter,
        known,
        nearby,
      ),
    [rows, doors, stones, elsewhere, query, filter, known, nearby],
  );
}
