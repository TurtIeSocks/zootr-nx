import type { RunRow } from "@/bindings";
import {
  GLOBAL_ONLY,
  isBootTab,
  isDevTab,
  type Mode,
  ownPane,
  type Section,
  SIDEBAR,
} from "@/lib/nav";
import type { Route } from "@/stores/route";

/** The sidebar to show: outside every run, a run's by its state and kind,
 * or an agent's run's. A run not read yet shows as one not started. */
export function modeOf(
  run: string | null,
  row: RunRow | undefined,
  boot: string | null = null,
): Mode {
  if (boot !== null) return "boot";
  if (run === null) return "outside";
  if (row?.state === "started") return "started";
  if (row?.run.kind.type === "ap") return "ap-unstarted";
  return row?.state === "ready" ? "ready" : "unstarted";
}

/** Whether `mode`'s sidebar lists the Settings page `section`. */
export const lists = (mode: Mode, section: Section) =>
  SIDEBAR[mode].some((b) =>
    b.entries.some((e) =>
      e === "groups"
        ? !ownPane(section)
        : typeof e === "object" && "section" in e && e.section === section,
    ),
  );

/** Where a route lands: its page, and what it is inside. */
type Landed = Pick<Route, "tab" | "run" | "boot">;

/** Where a route that can't show goes instead, or null when it can: the
 * run is gone (Playthroughs); a Settings page of the app's own, not a
 * run's (out of the run); a Randomizer page a started run refuses (Play);
 * a run's tab outside any run (Playthroughs). `loaded` says the runs have
 * been read, so one not in them is gone rather than not here yet. A tab
 * only Developer Tools show lands on Play once they're off.
 *
 * An agent's run holds its tracker alone: any other page opens outside it.
 * One that's gone (`bootGone`) lands on Agent runs, and with Developer
 * Tools off on Playthroughs. */
export function landing(
  route: Route,
  row: RunRow | undefined,
  loaded: boolean,
  devTools = true,
  bootGone = false,
): Landed | null {
  const { tab, section, run, boot } = route;
  const outside = (tab: Route["tab"]) => ({ tab, run: null, boot: null });
  if (boot !== null) {
    if (!devTools) return outside("Play");
    if (bootGone) return outside("AgentRuns");
    if (isBootTab(tab)) return null;
    const out = { ...route, ...outside(tab) };
    return landing(out, undefined, loaded) ?? outside(tab);
  }
  const inRun = { tab: "Play" as const, run, boot };
  if (run !== null && !row) return loaded ? outside("Play") : null;
  if (tab === "Settings") {
    if (run !== null && GLOBAL_ONLY.has(section)) return outside(tab);
    if (!lists(modeOf(run, row), section)) return inRun;
    return null;
  }
  if (!devTools && isDevTab(tab)) return inRun;
  if (run === null && tab !== "Play" && !isDevTab(tab)) return outside("Play");
  return null;
}
