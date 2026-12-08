import type { RunRow } from "@/bindings";
import { crumbs } from "@/shell/nav";
import { type Route, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";

/** What a run not read yet is called. */
const UNREAD = "Playthrough";

/** The breadcrumb of `route`, with the open run's name from `rows`. */
function trail(route: Route, rows: RunRow[]): string[] {
  const { tab, section, run } = route;
  if (run === null) return crumbs(tab, section);
  const name = rows.find((r) => r.run.id === run)?.run.name ?? UNREAD;
  return crumbs(tab, section, name);
}

/** The breadcrumb of the page showing, for a component. */
export function useTrail(): string[] {
  const route = useRoute();
  const rows = useRuns((s) => s.rows);
  return trail(route, rows);
}

/** The breadcrumb of the page showing now, for code outside a component. */
export const trailNow = () =>
  trail(useRoute.getState(), useRuns.getState().rows);
