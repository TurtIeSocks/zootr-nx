import type { RunRow } from "@/bindings";
import {
  GLOBAL_ONLY,
  isDevTab,
  type Mode,
  ownPane,
  type Section,
  SIDEBAR,
} from "@/lib/nav";
import type { Route } from "@/stores/route";

/** The sidebar to show: outside every run, or a run's by its state and
 * kind. A run not read yet shows as one not started. */
export function modeOf(run: string | null, row: RunRow | undefined): Mode {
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

/** Where a route that can't show goes instead, or null when it can: the
 * run is gone (Playthroughs); a Settings page of the app's own, not a
 * run's (out of the run); a Randomizer page a started run refuses (Play);
 * a run's tab outside any run (Playthroughs). `loaded` says the runs have
 * been read, so one not in them is gone rather than not here yet. A tab
 * only Developer Tools show lands on Play once they're off. */
export function landing(
  route: Route,
  row: RunRow | undefined,
  loaded: boolean,
  devTools = true,
): Pick<Route, "tab" | "run"> | null {
  const { tab, section, run } = route;
  if (run !== null && !row) return loaded ? { tab: "Play", run: null } : null;
  if (tab === "Settings") {
    if (run !== null && GLOBAL_ONLY.has(section)) return { tab, run: null };
    if (!lists(modeOf(run, row), section)) return { tab: "Play", run };
    return null;
  }
  if (!devTools && isDevTab(tab)) return { tab: "Play", run };
  if (run === null && tab !== "Play" && !isDevTab(tab))
    return { tab: "Play", run: null };
  return null;
}
