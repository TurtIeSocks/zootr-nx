import { useEffect } from "react";
import { landing, modeOf } from "@/shell/mode";
import type { Mode } from "@/shell/nav";
import { type Route, useRoute } from "@/stores/route";
import { useRunRow, useRuns } from "@/stores/runs";

/** The route to show: the one saved, or where it lands when it can't show
 * (see {@link landing}), which it then moves to. */
export function useLanding(): Route {
  const route = useRoute();
  const row = useRunRow(route.run);
  const loaded = useRuns((s) => s.loaded);
  const to = landing(route, row, loaded);
  const tab = to?.tab;
  const run = to?.run;
  useEffect(() => {
    if (tab !== undefined && run !== undefined) {
      useRoute.setState({ tab, run });
    }
  }, [tab, run]);
  return to ? { ...route, ...to } : route;
}

/** What the sidebar shows now: outside a run, or the open run by its
 * state. */
export function useMode(): Mode {
  const [run] = useRoute.usePath("run");
  return modeOf(run, useRunRow(run));
}
