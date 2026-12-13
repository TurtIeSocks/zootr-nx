import { getCurrentWindow } from "@tauri-apps/api/window";
import { Profiler, type ReactNode, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/app";
import { ErrorBoundary } from "@/components/error-boundary";
import { Toaster } from "@/components/ui/toast";
import { PopOut } from "@/features/window-frame";
import { sectionOf, TITLES } from "@/lib/items/layout";
import { startRenderWatch, watchCommit, watching } from "@/lib/render-watch";
import { applyTheme, followSystem } from "@/lib/theme";
import { Dev } from "@/routes/dev";
import { DrawerWindow } from "@/routes/pop-out/drawer-window";
import { MapWindow } from "@/routes/pop-out/map-window";
import { SectionWindow } from "@/routes/pop-out/section-window";
import { TrackerWindow } from "@/routes/pop-out/tracker-window";
import { ReportDialog } from "@/shell/report-dialog";
import { init, useUi } from "@/stores/ui";
import "@/styles/globals.css";

/** The pop outs by the labels `tauri.conf.json` gives them, what their bar
 * calls them, and whether they size themselves to what they draw. */
const WINDOWS: Record<string, [string, ReactNode, boolean]> = {
  tracker: ["Items", <TrackerWindow key="tracker" />, true],
  map: ["Map", <MapWindow key="map" />, false],
  minimap: ["Minimap", <MapWindow key="minimap" bare />, false],
  dev: ["Dev", <Dev key="dev" />, false],
};

/** What this window shows: a tracker section on its own, one of the pop
 * outs, or the app. */
const shown = (): ReactNode => {
  const label = getCurrentWindow().label;
  const section = sectionOf(label);
  if (section)
    return (
      <PopOut title={TITLES[section]} fits>
        <SectionWindow section={section} />
      </PopOut>
    );
  if (label === "drawer") return <DrawerWindow />;
  const pop = WINDOWS[label];
  if (!pop) return <App />;
  const [title, node, fits] = pop;
  return (
    <PopOut title={title} fits={fits}>
      {node}
    </PopOut>
  );
};

/** The tree, counted in a dev build: which store part a write moved, and how
 * many commits this window made. A freeze reported second-hand is otherwise a
 * guess about which of a hundred subscriptions caused it. */
const watched = (node: ReactNode) =>
  watching() ? (
    <Profiler id="window" onRender={watchCommit}>
      {node}
    </Profiler>
  ) : (
    node
  );

const root = document.getElementById("root");
// The first render waits for the saved view, so no tab shows its defaults
// first. A view that fails to load starts from the defaults.
init()
  .catch((e) => console.error("Couldn't load the view", e))
  .finally(() => {
    followSystem(() => useUi.getState().theme);
    useUi.subscribePath("theme", applyTheme);
    if (root) {
      if (watching()) startRenderWatch();
      createRoot(root).render(
        <StrictMode>
          <ErrorBoundary label="This window">{watched(shown())}</ErrorBoundary>
          <Toaster />
          <ReportDialog />
        </StrictMode>,
      );
    }
  });
