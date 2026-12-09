import { useEffect, useMemo } from "react";
import { ChecksView } from "@/checks/checks-view";
import { ErrorBoundary } from "@/components/error-boundary";
import { LoadGate } from "@/components/load-gate";
import { ItemsView } from "@/items/items-view";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { timeCommands } from "@/lib/timing";
import { cn } from "@/lib/utils";
import { LiveView } from "@/live/live-view";
import { MapTab } from "@/map/map-tab";
import { Setup } from "@/onboarding/setup";
import { GenerationToasts } from "@/play/generation-toasts";
import { PlayView } from "@/play/play-view";
import { SpoilerView } from "@/play/spoiler/spoiler-view";
import { PlaythroughsView } from "@/playthroughs/playthroughs-view";
import { followSaveRun } from "@/save/by-run";
import { SaveView } from "@/save/save-view";
import { SettingsView } from "@/settings/settings-view";
import { Find } from "@/shell/find/find";
import { HistoryRescue } from "@/shell/history-rescue";
import { useLanding } from "@/shell/hooks";
import { FILL_PANES, type Section, type Tab } from "@/shell/nav";
import { Topbar } from "@/shell/page-header";
import { Sidebar } from "@/shell/sidebar";
import { useTrail } from "@/shell/trail";
import { init as initAppLog } from "@/stores/app-log";
import { init as initChecks } from "@/stores/checks";
import { init as initConfig, useConfig } from "@/stores/config";
import { init as initItems } from "@/stores/items";
import { init as initLive } from "@/stores/live";
import { init as initRuns, useRuns } from "@/stores/runs";
import { init as initSeeds, useSeeds } from "@/stores/seeds";
import { decideSetup, useSetup } from "@/stores/setup";
import { followOpenRun } from "@/stores/tracked";
import { useUi } from "@/stores/ui";
import { init as initUpdate } from "@/stores/update";
import { TimelineView } from "@/timeline/timeline-view";

/** The view for each tab. */
const VIEWS: Record<Tab | "Settings", () => React.JSX.Element> = {
  Play: PlayView,
  Save: SaveView,
  Checks: ChecksView,
  Map: MapTab,
  Items: ItemsView,
  Timeline: TimelineView,
  Live: LiveView,
  Spoiler: SpoilerView,
  Settings: SettingsView,
};

/** Views that fill the window and scroll their own rows. */
const FILLS: (Tab | "Settings")[] = [
  "Checks",
  "Map",
  "Items",
  "Timeline",
  "Live",
  "Spoiler",
];

/** Whether the view showing fills the window, as a Settings pane may. */
const fills = (tab: Tab | "Settings", section: Section) =>
  FILLS.includes(tab) || (tab === "Settings" && FILL_PANES.has(section));

/** Starts every store the main window reads, and the update check. */
function start() {
  timeCommands(() => useConfig.getState().config.dev_tools);
  void initAppLog();
  void initLive();
  followOpenRun();
  followSaveRun();
  void initSeeds();
  void initChecks();
  void initRuns();
  void initItems();
  void initConfig();
  void initUpdate();
}

/** Starts the stores and shows the app once the config and history load. */
export function App() {
  const [config] = useConfig.usePath("loaded");
  const [seeds] = useSeeds.usePath("loaded");
  const [error] = useConfig.usePath("error");
  const [failed] = useSeeds.usePath("pollError");
  useEffect(start, []);
  // The config loaded but the history didn't: offer the ways out.
  if (config && !seeds && !error && failed) {
    return <HistoryRescue error={failed} />;
  }
  return (
    <LoadGate loaded={config && seeds} error={error ?? failed}>
      <First />
    </LoadGate>
  );
}

/** The setup stepper on a first launch, or while the game dump, a target or
 * a playthrough is missing, until it's done or skipped, then the app. Decided
 * once the runs are read, so saving the dump in the stepper doesn't end it. */
function First() {
  const [open] = useSetup.usePath("open");
  const [done] = useUi.usePath("welcome.done");
  const settled = useRuns((s) => s.loaded || s.error !== undefined);
  useEffect(() => {
    if (open === undefined && settled) decideSetup();
  }, [open, settled]);
  if (open === undefined) return null;
  return open && !done ? <Setup /> : <Shell />;
}

/** The sidebar, the top bar and the tab's view, with History's spoiler
 * sheet over them. */
function Shell() {
  const { tab, section, run } = useLanding();
  const scope = useMemo(() => scopeOf(run), [run]);
  // Outside a run Play is the page of playthroughs.
  const View = run === null && tab === "Play" ? PlaythroughsView : VIEWS[tab];
  const where = useTrail().at(-1)?.label ?? tab;
  return (
    <ScopeContext.Provider value={scope}>
      <div className="grid h-full grid-cols-[var(--sidebar-width)_minmax(0,1fr)] bg-canvas">
        <GenerationToasts />
        <Sidebar />
        <main className="flex min-h-0 min-w-0 flex-col">
          <Topbar />
          <div
            className={cn(
              "min-h-0 flex-1 px-8 pt-2",
              fills(tab, section)
                ? "flex flex-col pb-6"
                : "overflow-auto pb-12",
            )}
          >
            {/* A view that breaks leaves the sidebar working, and clears when
              another view opens. */}
            <ErrorBoundary label={where} resetKey={`${run}/${tab}/${section}`}>
              <View />
            </ErrorBoundary>
          </div>
        </main>
        <Find />
      </div>
    </ScopeContext.Provider>
  );
}
