import type { StoreApi } from "zustand";
import { create } from "zustand";
import { dotPath } from "zustand-dot";
import type { Section, Tab } from "@/lib/nav";

/** Where the app is: a page, and the run it is inside, if any. */
export interface Route {
  /** The view showing. */
  tab: Tab | "Settings";
  /** The Settings page showing. */
  section: Section;
  /** The playthrough open, or null outside every one. */
  run: string | null;
  /** The game an agent started that is open, read-only, by its folder's
   * name. Never with a run. */
  boot: string | null;
}

/** Where a first launch opens. */
export const ROUTE: Route = {
  tab: "Play",
  section: "settings",
  run: null,
  boot: null,
};

/** The route, in every window's own copy of the view. `ui.json` keeps it
 * (see {@link mirrorRoute}). */
export const useRoute = create<Route>()(dotPath((): Route => ROUTE));

/** Moves the saved `tab` and `section` into the route, outside any run. */
export function upgradeRoute(
  saved: Record<string, unknown>,
): Record<string, unknown> {
  const { tab, section, ...rest } = saved;
  return {
    ...rest,
    route: {
      tab: tab ?? ROUTE.tab,
      section: section ?? ROUTE.section,
      run: null,
      boot: null,
    },
  };
}

const same = (a: Route, b: Route) =>
  a.tab === b.tab &&
  a.section === b.section &&
  a.run === b.run &&
  a.boot === b.boot;

/** Keeps the route and the `route` branch of the saved view equal both
 * ways, so loading the view opens the saved page and moving saves it. */
export function mirrorRoute(ui: StoreApi<{ route: Route }>) {
  ui.subscribe(({ route }) => {
    if (!same(route, useRoute.getState())) useRoute.setState(route);
  });
  useRoute.subscribe((route) => {
    if (!same(route, ui.getState().route)) ui.setState({ route });
  });
}
