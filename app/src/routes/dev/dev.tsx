import React from "react";
import { usePaletteKey } from "@/components/palette/use-palette-key";
import { type PadOptions, usePad } from "@/features/window-frame";
import { Activity } from "@/routes/dev/activity";
import { ActorsTab } from "@/routes/dev/actors-tab";
import { Header } from "@/routes/dev/header";
import { ItemsTab } from "@/routes/dev/items-tab";
import { LiveReads } from "@/routes/dev/live-reads";
import { MeasureTab } from "@/routes/dev/measure-tab";
import { openPalette, openTab, PANEL, TABS, tabId } from "@/routes/dev/nav";
import { NotRunning } from "@/routes/dev/not-running";
import { Palette } from "@/routes/dev/palette";
import { Tabs } from "@/routes/dev/tabs";
import { TestsTab } from "@/routes/dev/tests-tab";
import { ValuesTab } from "@/routes/dev/values-tab";
import { WarpTab } from "@/routes/dev/warp-tab";
import { init, useDev } from "@/stores/dev";
import { type DevTab, useUi } from "@/stores/ui";

/** Each tab's body. */
const BODIES: Record<DevTab, React.JSX.Element> = {
  warp: <WarpTab />,
  actors: <ActorsTab />,
  items: <ItemsTab />,
  values: <ValuesTab />,
  measure: <MeasureTab />,
  tests: <TestsTab />,
};

/** L and R step through the tabs, the controller's place going along. */
const PAD: PadOptions = {
  section: (by) => {
    const at = TABS.findIndex((t) => t.id === useUi.getState().dev.tab);
    const next = TABS[(at + by + TABS.length) % TABS.length];
    if (next) openTab(next.id);
  },
};

/** The dev panel's window: a fixed header, six tabs and the activity
 * line, with Find anything over it on ⌘K. It floats over the game until
 * unpinned, and the controller drives it as an overlay a left stick click
 * brought up. */
export function Dev() {
  React.useEffect(() => {
    void init();
  }, []);

  usePaletteKey(openPalette);
  usePad(PAD);

  return (
    <div className="relative flex h-full flex-col bg-backdrop-canvas text-ink">
      <LiveReads />
      <Header />
      <Tabs />
      <DevError />
      <Body />
      <Activity />
      <Palette />
    </div>
  );
}

/** The open tab's body, or how to start the game while it can't be read
 * and no tab was picked since. */
function Body() {
  const tab = useUi((s) => s.dev.tab);
  const stopped = useDev((s) => !s.game.state && !!s.game.error && !s.browsing);

  return (
    <div
      role="tabpanel"
      id={PANEL}
      aria-labelledby={tabId(tab)}
      className="flex min-h-0 flex-1 flex-col overflow-auto p-3"
    >
      {stopped ? <NotRunning /> : BODIES[tab]}
    </div>
  );
}

/** Why the dev options didn't load. */
function DevError() {
  const error = useDev((s) => s.error);

  if (!error) return null;

  return (
    <p className="bg-danger-soft px-3 py-1.5 text-danger-ink text-xs">
      {error}
    </p>
  );
}
