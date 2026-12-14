import { ListedChecks } from "@/features/map-view/listed-checks";
import { usePanel } from "@/features/map-view/panel-store";
import { offMap, rowsOn } from "@/lib/map/levels";

/** Beside the map: the checks the map around it shows on its level, then
 * those no map shows. */
export function MapList() {
  const state = usePanel((s) => s.state);
  const level = usePanel((s) => s.level);
  const rows = usePanel((s) => s.rows);
  const hidden = usePanel((s) => s.hidden);

  const here = rowsOn(state, level, rows, hidden);
  const off = offMap(state, rows);

  return <ListedChecks here={here} off={off} />;
}
