import { useMemo } from "react";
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

/** The breadcrumb of the page at `tab` and `section`, inside run `run` called
 * `name`, with `first` the schema's first group, where a defaults page's
 * group leads. */
function crumbsOf(
  { tab, section, run }: Route,
  name: string | null,
  first: string | undefined,
): Crumb[] {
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

/** What run `id` is called in `rows`: a run not read yet has no name. */
const nameIn = (rows: RunRow[], id: string | null) =>
  id === null ? null : (rows.find((r) => r.run.id === id)?.run.name ?? UNREAD);

/** The breadcrumb of `route`, with the open run's name from `rows`, and
 * `first` the schema's first group, where a defaults page's group leads. */
export function trail(
  route: Route,
  rows: RunRow[],
  first: string | undefined,
): Crumb[] {
  return crumbsOf(route, nameIn(rows, route.run), first);
}

/** The breadcrumb of the page showing, for a component. It reads the
 * route's parts and the open run's name, so another run changing doesn't
 * draw it. */
export function useTrail(): Crumb[] {
  const [tab] = useRoute.usePath("tab");
  const [section] = useRoute.usePath("section");
  const [run] = useRoute.usePath("run");
  const name = useRuns((s) => nameIn(s.rows, run));
  const first = useConfig((s) => s.groups[0]?.name);
  return useMemo(
    () => crumbsOf({ tab, section, run }, name, first),
    [tab, section, run, name, first],
  );
}

/** The breadcrumb of the page showing now, for code outside a component. */
export const trailNow = () =>
  trail(
    useRoute.getState(),
    useRuns.getState().rows,
    useConfig.getState().groups[0]?.name,
  );
