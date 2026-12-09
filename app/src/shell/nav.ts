import {
  Activity,
  Backpack,
  Clock,
  FileText,
  FlaskConical,
  Gamepad2,
  Hammer,
  Heart,
  LayoutGrid,
  Lightbulb,
  ListChecks,
  type LucideIcon,
  Map as MapIcon,
  MonitorPlay,
  Music,
  Package,
  Palette,
  Pin,
  Route,
  Save,
  ScrollText,
  Settings,
  Settings2,
  Shuffle,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";

import type { PlayTab } from "@/stores/ui";

/** The views that aren't settings. */
export type Tab =
  | "Play"
  | "Save"
  | "Checks"
  | "Map"
  | "Items"
  | "Timeline"
  | "Live"
  | "Spoiler";

/** A tab's name where it isn't its id. */
const TAB_LABELS: Partial<Record<Tab, string>> = {
  Save: "Save Editor",
  Spoiler: "Spoiler Log",
};

/** What the sidebar and breadcrumb call `tab`. */
export const tabLabel = (tab: Tab) => TAB_LABELS[tab] ?? tab;

/** Play and Save, above the run's views. */
export const TOP_TABS: [Tab, LucideIcon][] = [
  ["Play", Gamepad2],
  ["Save", Save],
];

/** A run's Play folders, in order: each one's label and icon. Build is a
 * standard run's seed and its settings. */
export const PLAY_FOLDERS: Record<
  Extract<PlayTab, "standard" | "favorites">,
  { label: string; icon: LucideIcon }
> = {
  standard: { label: "Build", icon: Hammer },
  favorites: { label: "Favorites", icon: Heart },
};

/** The run's views, under This Run. */
export const RUN_TABS: [Tab, LucideIcon][] = [
  ["Checks", ListChecks],
  ["Map", MapIcon],
  ["Items", Backpack],
  ["Timeline", Clock],
  ["Live", Activity],
  ["Spoiler", ScrollText],
];

/** Each tab's icon. */
export const TAB_ICONS: Record<Tab, LucideIcon> = Object.fromEntries([
  ...TOP_TABS,
  ...RUN_TABS,
]) as Record<Tab, LucideIcon>;

/** A schema group name, or one of the app's own panes. */
export type Section = string;

/** The app's own panes, by section id. */
export const APP_PANES: [Section, string, LucideIcon][] = [
  ["settings", "Settings", Settings],
  ["targets", "Targets", MonitorPlay],
  ["logs", "Logs", FileText],
  ["test", "Test Setup", FlaskConical],
];

/** The randomizer's own panes, after the schema's groups. */
export const RANDOMIZER_PANES: [Section, string, LucideIcon][] = [
  ["plando", "Plando", Pin],
  ["mods", "Mods", Package],
  ["colors", "Colors", Palette],
  ["audio", "Audio", Music],
];

/** Panes that fill the window and scroll their own rows. */
export const FILL_PANES: ReadonlySet<Section> = new Set(["logs"]);

/** Panes only developer tools show. */
const DEV_PANES: ReadonlySet<Section> = new Set(["test"]);

/** Whether `section` shows, with developer tools on or off. */
export const shows = (section: Section, devTools: boolean) =>
  devTools || !DEV_PANES.has(section);

export const appPane = (section: Section) =>
  APP_PANES.find(([id]) => id === section);

/** One of the app's or the randomizer's own panes, not a schema group. */
export const ownPane = (section: Section) =>
  [...APP_PANES, ...RANDOMIZER_PANES].find(([id]) => id === section);

/** Groups the schema has, or may grow. Any other group gets `Settings2`. */
const GROUP_ICONS: Record<string, LucideIcon> = {
  Enhancements: SlidersHorizontal,
  "Logic & Access": Route,
  Inventory: Package,
  Shuffles: Shuffle,
  Hints: Lightbulb,
  Pro: Sparkles,
};

export const groupIcon = (group: string) => GROUP_ICONS[group] ?? Settings2;

/** What the sidebar shows: outside every run, or inside one by its state
 * and kind. */
export type Mode = "outside" | "unstarted" | "ap-unstarted" | "started";

/** One sidebar item: a tab (the Playthroughs page is Play outside a run),
 * an own pane, or every schema group. */
export type Entry =
  | { tab: Tab; label?: string; icon?: LucideIcon }
  | { section: Section }
  | "groups";

/** A titled run of sidebar items. A global one is marked with a globe. */
export interface Block {
  title?: string;
  global?: boolean;
  entries: Entry[];
}

const PLAY: Entry = { tab: "Play" };
const SAVE: Entry = { tab: "Save" };
const PLAYTHROUGHS: Entry = {
  tab: "Play",
  label: "Playthroughs",
  icon: LayoutGrid,
};
const own = (...sections: Section[]): Entry[] =>
  sections.map((section) => ({ section }));
const RANDOMIZER: Entry[] = ["groups", ...own("plando", "mods")];
const COSMETICS = own("colors", "audio");
const LOGS = own("logs");

/** The sidebar's blocks for each mode. */
export const SIDEBAR: Record<Mode, Block[]> = {
  outside: [
    { entries: [PLAYTHROUGHS] },
    { title: "Global Randomizer", global: true, entries: RANDOMIZER },
    { title: "Global Cosmetics", global: true, entries: COSMETICS },
    { title: "App", entries: own("settings", "targets", "logs", "test") },
  ],
  unstarted: [
    { entries: [PLAY] },
    { title: "Randomizer", entries: RANDOMIZER },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
  // The slot file brings its settings and has no plando, but mods still
  // go on the game.
  "ap-unstarted": [
    { entries: [PLAY] },
    { title: "Randomizer", entries: own("mods") },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
  started: [
    { entries: [PLAY, SAVE] },
    { title: "This Run", entries: RUN_TABS.map(([tab]) => ({ tab })) },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
};

/** Panes that set the app, not a draft: a run has no version of them. */
export const GLOBAL_ONLY: ReadonlySet<Section> = new Set([
  "settings",
  "targets",
  "test",
]);

/** Where a page sits, for the topbar: the run's name inside one, else
 * Global for the draft's pages and App for the app's own. Outside a run,
 * Play is the Playthroughs page. */
export function crumbs(
  tab: Tab | "Settings",
  section: Section,
  run: string | null = null,
): string[] {
  const page =
    tab === "Settings"
      ? (ownPane(section)?.[1] ?? section)
      : run === null
        ? "Playthroughs"
        : tabLabel(tab);
  if (run !== null) return ["Playthroughs", run, page];
  if (tab !== "Settings") return [page];
  return [appPane(section) ? "App" : "Global", page];
}
