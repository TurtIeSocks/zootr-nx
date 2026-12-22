import { useEffect } from "react";
import type { Mode } from "@/lib/nav";
import { landing, modeOf } from "@/shell/mode";
import { useBoots } from "@/stores/boots";
import { useDevTools } from "@/stores/config";
import { type Route, useRoute } from "@/stores/route";
import { rowIn, useRuns } from "@/stores/runs";

/** The route to show: the one saved, or where it lands when it can't show
 * (see {@link landing}), which it then moves to. Each part of where it
 * lands is its own selector, so a row changing in ways that move nothing
 * draws nothing. */
export function useLanding(): Route {
  const tab = useRoute((s) => s.tab);
  const section = useRoute((s) => s.section);
  const run = useRoute((s) => s.run);
  const boot = useRoute((s) => s.boot);
  const bootGone = useBoots(
    (s) => boot !== null && s.loaded && !s.rows.some((r) => r.id === boot),
  );

  const devTools = useDevTools();

  const landed = (s: { rows: Parameters<typeof rowIn>[0]; loaded: boolean }) =>
    landing(
      { tab, section, run, boot },
      rowIn(s.rows, run),
      s.loaded,
      devTools,
      bootGone,
    );

  const toTab = useRuns((s) => landed(s)?.tab);
  const toRun = useRuns((s) => landed(s)?.run);
  const toBoot = useRuns((s) => landed(s)?.boot);

  const to =
    toTab !== undefined && toRun !== undefined && toBoot !== undefined
      ? { tab: toTab, section, run: toRun, boot: toBoot }
      : undefined;

  useEffect(() => {
    if (toTab !== undefined && toRun !== undefined && toBoot !== undefined) {
      useRoute.setState({ tab: toTab, run: toRun, boot: toBoot });
    }
  }, [toTab, toRun, toBoot]);

  return to ?? { tab, section, run, boot };
}

/** What the sidebar shows now: outside a run, the open run by its state,
 * or the agent's run open. */
export function useMode(): Mode {
  const run = useRoute((s) => s.run);
  const boot = useRoute((s) => s.boot);

  return useRuns((s) => modeOf(run, rowIn(s.rows, run), boot));
}
