import type { RunRow } from "@/bindings";
import { appPane, crumbs } from "@/shell/nav";
import { useConfig } from "@/stores/config";
import { type Route, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import type { Place } from "@/stores/shell";

/** What a run not read yet is called. */
const UNREAD = "Playthrough";

/** One part of a breadcrumb, with the place it opens: none for the page
 * showing, which is the last. */
export interface Crumb {
  label: string;
  place?: Place;
}

/** The breadcrumb of `route`, with the open run's name from `rows`, and
 * `first` the schema's first group, where a defaults page's group leads. */
export function trail(
  route: Route,
  rows: RunRow[],
  first: string | undefined,
): Crumb[] {
  const { tab, section, run } = route;
  const name =
    run === null
      ? null
      : (rows.find((r) => r.run.id === run)?.run.name ?? UNREAD);
  const labels = crumbs(tab, section, name);
  // Every part but the last opens the place its words name.
  const places: Place[] =
    run === null
      ? [{ section: appPane(section) ? "settings" : (first ?? "settings") }]
      : [
          { tab: "Play", run: null },
          { tab: "Play", run },
        ];
  return labels.map((label, i) => ({
    label,
    ...(i < labels.length - 1 && { place: places[i] }),
  }));
}

/** The breadcrumb of the page showing, for a component. */
export function useTrail(): Crumb[] {
  const route = useRoute();
  const rows = useRuns((s) => s.rows);
  const first = useConfig((s) => s.groups[0]?.name);
  return trail(route, rows, first);
}

/** The breadcrumb of the page showing now, for code outside a component. */
export const trailNow = () =>
  trail(
    useRoute.getState(),
    useRuns.getState().rows,
    useConfig.getState().groups[0]?.name,
  );
