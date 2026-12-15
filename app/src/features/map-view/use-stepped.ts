import { useMemo } from "react";
import type { Row } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { stepRows } from "@/lib/map/steps";
import { useBench } from "@/stores/bench";
import { useChecks } from "@/stores/checks";

/** The checks' rows as the map draws them: as they are on any map, and on
 * the Dev map's at the slider's step. Kept, because the map's derives take
 * it as a dep. */
export function useStepped(): Row[] {
  const rows = useChecks((s) => s.rows);
  const step = useBench((s) => s.step);
  const hero = useBench((s) => s.hero);

  const bench = usePanel((s) => s.bench);

  return useMemo(
    () => (bench ? stepRows(rows, step, hero) : rows),
    [bench, rows, step, hero],
  );
}
