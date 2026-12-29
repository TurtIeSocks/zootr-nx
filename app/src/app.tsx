import { useEffect, useMemo } from "react";
import { ErrorBoundary } from "@/components/error-boundary";
import { LoadGate } from "@/components/load-gate";
import { GenerationToasts } from "@/features/generate";
import { Setup } from "@/features/onboarding";
import { FILL_PANES, type Section, type Tab } from "@/lib/nav";
import { followSaveRun } from "@/lib/save/by-run";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { timeCommands } from "@/lib/timing";
import { useTrail } from "@/lib/trail";
import { cn } from "@/lib/utils";
import { AgentRuns } from "@/routes/agent-runs";
import { Checks } from "@/routes/checks";
import { DevMap } from "@/routes/dev-map";
import { Items } from "@/routes/items";
import { Live } from "@/routes/live";
import { MapTab } from "@/routes/map-tab";
import { Play } from "@/routes/play";
import { Playthroughs } from "@/routes/playthroughs";
import { Save } from "@/routes/save";
import { Settings as SettingsRoute } from "@/routes/settings";
import { Spoiler } from "@/routes/spoiler";
import { Timeline } from "@/routes/timeline";
import { Find, HistoryRescue, Sidebar, Topbar, useLanding } from "@/shell";
import { init as initAppLog } from "@/stores/app-log";
import { init as initBoots } from "@/stores/boots";
import { init as initChecks } from "@/stores/checks";
import { init as initConfig, useConfig } from "@/stores/config";
import { init as initItems } from "@/stores/items";
import { init as initLive } from "@/stores/live";
import { init as initQuickReports } from "@/stores/quick-report";
import { init as initRuns, useRuns } from "@/stores/runs";
import { init as initSeeds, useSeeds } from "@/stores/seeds";
import { decideSetup, useSetup } from "@/stores/setup";
import { followOpenRun } from "@/stores/tracked";
import { useUi } from "@/stores/ui";
import { init as initUpdate } from "@/stores/update";

/** The view for each tab. */
const VIEWS: Record<Tab | "Settings", () => React.JSX.Element> = {
  Play,
  Save,
  Checks,
  Map: MapTab,
  Items,
  Timeline,
  Live,
  Spoiler,
  DevMap,
  AgentRuns,
  Settings: SettingsRoute,
};

/** Views that fill the window and scroll their own rows. */
const FILLS: (Tab | "Settings")[] = [
  "Checks",
  "Map",
  "Items",
  "Timeline",
  "Live",
  "Spoiler",
  "DevMap",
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
  void initBoots();
  void initItems();
  void initConfig();
  void initUpdate();
  void initQuickReports();
}

/** Starts the stores and shows the app once the config and history load. */
export function App() {
  const config = useConfig((s) => s.loaded);
  const seeds = useSeeds((s) => s.loaded);
  const error = useConfig((s) => s.error);
  const failed = useSeeds((s) => s.pollError);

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
  const open = useSetup((s) => s.open);
  const done = useUi((s) => s.welcome.done);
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
  const { tab, section, run, boot } = useLanding();
  const where = useTrail().at(-1)?.label ?? tab;

  // Outside a run Play is the page of playthroughs.
  const View = run === null && tab === "Play" ? Playthroughs : VIEWS[tab];

  const scope = useMemo(() => scopeOf(run), [run]);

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
            <ErrorBoundary
              label={where}
              resetKey={`${run ?? boot}/${tab}/${section}`}
            >
              <View />
            </ErrorBoundary>
          </div>
        </main>
        <Find />
      </div>
    </ScopeContext.Provider>
  );
}
