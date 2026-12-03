import { getCurrentWindow } from "@tauri-apps/api/window";
import { type ReactNode, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/app";
import { ErrorBoundary } from "@/components/error-boundary";
import { DevWindow } from "@/dev/dev-window";
import { sectionOf } from "@/items/layout";
import { SectionWindow } from "@/items/section-window";
import { TrackerWindow } from "@/items/tracker-window";
import { applyTheme, followSystem } from "@/lib/theme";
import { MapWindow } from "@/map/map-window";
import { init, useUi } from "@/stores/ui";
import "@/styles/globals.css";

/** The pop outs, by the labels `tauri.conf.json` gives them. */
const WINDOWS: Record<string, ReactNode> = {
  tracker: <TrackerWindow />,
  map: <MapWindow />,
  dev: <DevWindow />,
};

/** What this window shows: a tracker section on its own, one of the pop
 * outs, or the app. */
const shown = (): ReactNode => {
  const label = getCurrentWindow().label;
  const section = sectionOf(label);
  return section ? (
    <SectionWindow section={section} />
  ) : (
    (WINDOWS[label] ?? <App />)
  );
};

const root = document.getElementById("root");
// The first render waits for the saved view, so no tab shows its defaults
// first. A view that fails to load starts from the defaults.
init()
  .catch((e) => console.error("Couldn't load the view", e))
  .finally(() => {
    followSystem(() => useUi.getState().theme);
    useUi.subscribePath("theme", applyTheme);
    if (root) {
      createRoot(root).render(
        <StrictMode>
          <ErrorBoundary label="This window">{shown()}</ErrorBoundary>
        </StrictMode>,
      );
    }
  });
