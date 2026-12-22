import { useMemo } from "react";
import type { BootRow, RunRow } from "@/bindings";
import { appPane, crumbs } from "@/lib/nav";
import { bootNameIn, useBoots } from "@/stores/boots";
import { useConfig } from "@/stores/config";
import { type Route, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import type { Place } from "@/stores/shell";

/** What a run not read yet is called. */
const UNREAD = "Playthrough";

/** What an agent's run not read yet is called. */
const BOOT_UNREAD = "Agent run";

/** One part of a breadcrumb, with the place it opens: none for the page
 * showing, which is the last. */
export interface Crumb {
  label: string;
  place?: Place;
}

/** The breadcrumb of the page at `tab` and `section`, inside run `run` called
 * `name` or agent's run `boot` called `bootName`, with `first` the schema's
 * first group, where a defaults page's group leads. */
function crumbsOf(
  { tab, section, run, boot }: Route,
  name: string | null,
  bootName: string | null,
  first: string | undefined,
): Crumb[] {
  const labels = crumbs(tab, section, name, bootName);
  // Every part but the last opens the place its words name.
  const places: Place[] =
    boot !== null
      ? [
          { tab: "AgentRuns", boot: null },
          { tab: "Checks", boot },
        ]
      : run === null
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

/** What agent's run `id` is called in `rows`. */
const bootIn = (rows: BootRow[], id: string | null) =>
  id === null ? null : (bootNameIn(rows, id) ?? BOOT_UNREAD);

/** The breadcrumb of `route`, with the open run's name from `rows`, an
 * agent's run's from `boots`, and `first` the schema's first group, where
 * a defaults page's group leads. */
export function trail(
  route: Route,
  rows: RunRow[],
  boots: BootRow[],
  first: string | undefined,
): Crumb[] {
  const boot = bootIn(boots, route.boot);
  return crumbsOf(route, nameIn(rows, route.run), boot, first);
}

/** The breadcrumb of the page showing, for a component. It reads the
 * route's parts and the open run's name, so another run changing doesn't
 * draw it. */
export function useTrail(): Crumb[] {
  const tab = useRoute((s) => s.tab);
  const section = useRoute((s) => s.section);
  const run = useRoute((s) => s.run);
  const boot = useRoute((s) => s.boot);
  const name = useRuns((s) => nameIn(s.rows, run));
  const bootName = useBoots((s) => bootIn(s.rows, boot));
  const first = useConfig((s) => s.groups[0]?.name);

  return useMemo(
    () => crumbsOf({ tab, section, run, boot }, name, bootName, first),
    [tab, section, run, boot, name, bootName, first],
  );
}

/** The breadcrumb of the page showing now, for code outside a component. */
export const trailNow = () =>
  trail(
    useRoute.getState(),
    useRuns.getState().rows,
    useBoots.getState().rows,
    useConfig.getState().groups[0]?.name,
  );
