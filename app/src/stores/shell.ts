import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands } from "@/bindings";
import { call } from "@/lib/api";
import type { Edit } from "@/lib/checks/rows";
import { DUMP_GONE, NEED_DUMP, NEED_TARGET } from "@/lib/config";
import type { Section, Tab } from "@/lib/nav";
import { useConfig } from "@/stores/config";
import type { PagesMoments } from "@/stores/moments-pages";
import type { PlayMoments } from "@/stores/moments-play";
import type { SettingsMoments } from "@/stores/moments-settings";
import { type Route, useRoute } from "@/stores/route";

/** The main window's moments: what's open, and what was sent where. */
interface Shell {
  /** The installed seed whose spoiler was revealed. */
  revealed?: number;
  /** The check whose note or name is being edited. Kept by hash, so the
   * dialog follows the row through a reload and outlives its filter. */
  checkText?: { hash: string; edit: Edit };
  /** How many unsaved bars show. The drift bar steps aside for them. */
  unsaved?: number;
  /** How many unsaved bars each page holds, by {@link pageKey}. */
  drafts?: Record<string, number>;
  /** The search over the whole app is open. */
  find?: boolean;
  /** Settings' own moments, and the pieces several pages show. */
  settings?: SettingsMoments;
  /** Play's, Playthroughs' and the runs' moments. */
  play?: PlayMoments;
  /** Save's, the map's, setup's and the targets' moments. */
  pages?: PagesMoments;
}

/** The shell store. Not saved: every launch starts with nothing open. */
export const useShell = create<Shell>()(dotPath((): Shell => ({})));

/** What of the route changes to be inside `run` or `boot`, never both:
 * null leaves the one open, undefined for both stays where the app is. */
function inside(
  run: string | null | undefined,
  boot?: string | null,
): Partial<Route> {
  return run === undefined && boot === undefined
    ? {}
    : { run: run ?? null, boot: boot ?? null };
}

/** Opens Settings at `section`, or at the first settings group. A run of
 * null leaves the run open, undefined stays in it. */
export function openSettings(section?: Section, run?: string | null) {
  useRoute.setState({
    section: section ?? useConfig.getState().groups[0]?.name ?? "settings",
    tab: "Settings",
    ...inside(run),
  });
}

/** A place in the app a link can open: a settings section or a tab. `run` is the playthrough it opens in, the
 * current one unless said, or null for none. `boot` is the agent's run a tab opens in, as `run` is. */
export type Place = (
  | { section: Section }
  | { tab: Tab; boot?: string | null }
) & {
  run?: string | null;
};

/** Opens `place`, the way the sidebar does. */
export function go(place: Place) {
  if ("section" in place) return openSettings(place.section, place.run);
  useRoute.setState({
    tab: place.tab,
    ...inside(place.run, place.boot),
  });
}

/** Opens Settings with the game dump field focused. */
export function openDumpField() {
  openSettings("settings");
  // The page draws on the next frame.
  setTimeout(() => document.getElementById("game")?.focus(), 50);
}

/** Each reason nothing can be built or installed that a page fixes, and
 * how to open that page. */
const FIXES = new Map<string, () => void>([
  [NEED_DUMP, openDumpField],
  [DUMP_GONE, openDumpField],
  [NEED_TARGET, () => openSettings("targets")],
]);

/** Whether a page fixes `why`, a reason nothing can be built or installed. */
export const fixable = (why: string) => FIXES.has(why);

/** Opens where `why`, a reason nothing can be built or installed, is fixed.
 * False for a reason no page fixes. */
export function fix(why: string): boolean {
  const open = FIXES.get(why);
  open?.();
  return !!open;
}

/** A sidebar page's key in `drafts`: a Settings section, or a tab. */
export const pageKey = (tab: Tab | "Settings", section: Section) =>
  tab === "Settings" ? `section:${section}` : `tab:${tab}`;

/** Counts an unsaved bar in while it shows, so the drift bar steps aside,
 * and marks the page it shows on. Returns the effect's cleanup, which
 * counts it back out. */
export function claimFoot() {
  const { tab, section } = useRoute.getState();
  const key = pageKey(tab, section);
  const bump = (by: number) =>
    useShell.setPath("drafts", (d = {}) => ({
      ...d,
      [key]: (d[key] ?? 0) + by,
    }));
  useShell.setPath("unsaved", (n = 0) => n + 1);
  bump(1);
  return () => {
    useShell.setPath("unsaved", (n = 0) => n - 1);
    bump(-1);
  };
}

/** Whether the page under `key` holds an unsaved bar. */
export const useHasDraft = (key: string) =>
  useShell((s) => (s.drafts?.[key] ?? 0) > 0);

/** Opens the dev panel in its own window. */
export const openDev = () => call(commands.devPopOut());

/** Opens the text dialog on a check's note or name. */
export const openCheckText = (hash: string, edit: Edit) =>
  useShell.setPath("checkText", { hash, edit });

/** Closes the check text dialog. */
export const closeCheckText = () => useShell.setPath("checkText", undefined);
