import { useEffect } from "react";
import { landing, modeOf } from "@/shell/mode";
import type { Mode } from "@/shell/nav";
import { type Route, useRoute } from "@/stores/route";
import { rowIn, useRuns } from "@/stores/runs";

/** The route to show: the one saved, or where it lands when it can't show
 * (see {@link landing}), which it then moves to. Each part of where it
 * lands is its own selector, so a row changing in ways that move nothing
 * draws nothing. */
export function useLanding(): Route {
  const [tab] = useRoute.usePath("tab");
  const [section] = useRoute.usePath("section");
  const [run] = useRoute.usePath("run");
  const landed = (s: { rows: Parameters<typeof rowIn>[0]; loaded: boolean }) =>
    landing({ tab, section, run }, rowIn(s.rows, run), s.loaded);
  const toTab = useRuns((s) => landed(s)?.tab);
  const toRun = useRuns((s) => landed(s)?.run);
  useEffect(() => {
    if (toTab !== undefined && toRun !== undefined) {
      useRoute.setState({ tab: toTab, run: toRun });
    }
  }, [toTab, toRun]);
  return toTab !== undefined && toRun !== undefined
    ? { tab: toTab, section, run: toRun }
    : { tab, section, run };
}

/** What the sidebar shows now: outside a run, or the open run by its
 * state. */
export function useMode(): Mode {
  const [run] = useRoute.usePath("run");
  return useRuns((s) => modeOf(run, rowIn(s.rows, run)));
}
