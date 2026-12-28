import {
  Activity,
  Backpack,
  Bot,
  Boxes,
  Clock,
  DoorOpen,
  FileText,
  FlaskConical,
  Gamepad2,
  LayoutGrid,
  Lightbulb,
  ListChecks,
  ListX,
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
  Skull,
  SlidersHorizontal,
  Sparkles,
  Store,
} from "lucide-react";

/** The views that aren't settings. */
export type Tab =
  | "Play"
  | "Save"
  | "Checks"
  | "Map"
  | "Items"
  | "Timeline"
  | "Live"
  | "Spoiler"
  | "DevMap"
  | "AgentRuns";

/** A tab's name where it isn't its id. */
const TAB_LABELS: Partial<Record<Tab, string>> = {
  AgentRuns: "Agent runs",
  DevMap: "Dev map",
  Save: "Save Editor",
  Spoiler: "Spoiler Log",
};

/** What the sidebar and breadcrumb call `tab`. */
export const tabLabel = (tab: Tab) => TAB_LABELS[tab] ?? tab;

/** Play and Save, above the run's views. Play is the run's own item. */
export const TOP_TABS: [Tab, LucideIcon][] = [
  ["Play", Gamepad2],
  ["Save", Save],
];

/** The run's views, under Tracker. */
export const RUN_TABS: [Tab, LucideIcon][] = [
  ["Checks", ListChecks],
  ["Map", MapIcon],
  ["Items", Backpack],
  ["Timeline", Clock],
  ["Live", Activity],
  ["Spoiler", ScrollText],
];

/** The tabs only Developer Tools show, in the sidebar's Developer block. */
const DEV_TAB_LIST: [Tab, LucideIcon][] = [
  ["DevMap", FlaskConical],
  ["AgentRuns", Bot],
];

/** The views of a game an agent started: what its save holds. */
const BOOT_TABS: Tab[] = ["Checks", "Map", "Items"];

/** The tabs only Developer Tools show. */
const DEV_TABS: ReadonlySet<Tab | "Settings"> = new Set(
  DEV_TAB_LIST.map(([tab]) => tab),
);

/** Whether `tab` waits for Developer Tools. */
export const isDevTab = (tab: Tab | "Settings") => DEV_TABS.has(tab);

/** Each tab's icon. */
export const TAB_ICONS: Record<Tab, LucideIcon> = Object.fromEntries([
  ...TOP_TABS,
  ...RUN_TABS,
  ...DEV_TAB_LIST,
]) as Record<Tab, LucideIcon>;

/** A schema group name, or one of the app's own panes. */
export type Section = string;

/** The app's own panes, by section id. */
export const APP_PANES: [Section, string, LucideIcon][] = [
  ["settings", "Settings", Settings],
  ["targets", "Targets", MonitorPlay],
  ["logs", "Logs", FileText],
];

/** The randomizer's own panes, after the schema's groups. */
export const RANDOMIZER_PANES: [Section, string, LucideIcon][] = [
  ["plando", "Plando", Pin],
  ["locations", "Locations", ListX],
  ["mods", "Mods", Package],
  ["colors", "Colors", Palette],
  ["audio", "Audio", Music],
];

/** Panes that fill the window and scroll their own rows. */
export const FILL_PANES: ReadonlySet<Section> = new Set(["logs"]);

export const appPane = (section: Section) =>
  APP_PANES.find(([id]) => id === section);

/** One of the app's or the randomizer's own panes, not a schema group. */
export const ownPane = (section: Section) =>
  [...APP_PANES, ...RANDOMIZER_PANES].find(([id]) => id === section);

/** Groups the schema has, or may grow. Any other group gets `Settings2`. */
const GROUP_ICONS: Record<string, LucideIcon> = {
  Logic: Route,
  Access: DoorOpen,
  Shuffles: Shuffle,
  "Item Pool": Boxes,
  Shops: Store,
  Hints: Lightbulb,
  Enemies: Skull,
  Enhancements: SlidersHorizontal,
  Inventory: Package,
  Pro: Sparkles,
};

export const groupIcon = (group: string) => GROUP_ICONS[group] ?? Settings2;

/** What the sidebar shows: outside every run, inside one by its state and
 * kind, or inside a game an agent started. */
export type Mode =
  "outside" | "unstarted" | "ready" | "ap-unstarted" | "started" | "boot";

/** One sidebar item: a tab (the Playthroughs page is Play outside a run),
 * an own pane, every schema group, or a hairline between two runs of items. */
export type Entry =
  | { tab: Tab; label?: string; icon?: LucideIcon; dev?: true }
  | { section: Section }
  | "groups"
  | "hairline";

/** Whether the sidebar and Find list `entry`: a tab for Developer Tools
 * only waits for them. */
export const shows = (entry: Entry, devTools: boolean) =>
  devTools || typeof entry !== "object" || !("tab" in entry) || !entry.dev;

/** A titled run of sidebar items. A global one is marked with a globe. */
export interface Block {
  title?: string;
  global?: boolean;
  entries: Entry[];
}

const SAVE: Entry = { tab: "Save" };
const PLAYTHROUGHS: Entry = {
  tab: "Play",
  label: "Playthroughs",
  icon: LayoutGrid,
};
const own = (...sections: Section[]): Entry[] =>
  sections.map((section) => ({ section }));
const RANDOMIZER: Entry[] = ["groups", ...own("plando", "locations", "mods")];
const COSMETICS = own("colors", "audio");
const LOGS = own("logs");

/** The sidebar's blocks for each mode. Inside a run, Play is the run's own
 * item above them, so no block has it. */
export const SIDEBAR: Record<Mode, Block[]> = {
  outside: [
    { entries: [PLAYTHROUGHS] },
    {
      title: "Defaults",
      global: true,
      entries: [...RANDOMIZER, "hairline", ...COSMETICS],
    },
    {
      title: "Developer",
      entries: DEV_TAB_LIST.map(([tab]) => ({ tab, dev: true as const })),
    },
    { title: "App", entries: own("settings", "targets", "logs") },
  ],
  unstarted: [
    { title: "Settings", entries: RANDOMIZER },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
  // Generated, not played: its seed's tracker from a new file, and its
  // settings still open to change before Regenerate.
  ready: [
    { title: "Tracker", entries: RUN_TABS.map(([tab]) => ({ tab })) },
    { title: "Settings", entries: RANDOMIZER },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
  // The slot file brings its settings and has no plando, but mods still
  // go on the game.
  "ap-unstarted": [
    { title: "Settings", entries: own("mods") },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
  started: [
    { entries: [SAVE] },
    { title: "Tracker", entries: RUN_TABS.map(([tab]) => ({ tab })) },
    { title: "Cosmetics", entries: COSMETICS },
    { entries: LOGS },
  ],
  boot: [{ title: "Tracker", entries: BOOT_TABS.map((tab) => ({ tab })) }],
};

/** Whether `tab` is one of a game an agent started. */
export const isBootTab = (tab: Tab | "Settings") =>
  BOOT_TABS.some((t) => t === tab);

/** Panes that set the app, not a draft: a run has no version of them. */
export const GLOBAL_ONLY: ReadonlySet<Section> = new Set([
  "settings",
  "targets",
]);

/** Where a page sits, for the topbar: the run's name inside one, else
 * Defaults for the draft's pages and App for the app's own. Outside a run,
 * Play is the Playthroughs page. A tab for Developer Tools has no run: it
 * follows the Defaults. Inside a game an agent started, `boot` is its
 * name. */
export function crumbs(
  tab: Tab | "Settings",
  section: Section,
  run: string | null = null,
  boot: string | null = null,
): string[] {
  if (isDevTab(tab)) return ["Developer", tabLabel(tab as Tab)];
  if (boot !== null && isBootTab(tab))
    return [tabLabel("AgentRuns"), boot, tabLabel(tab as Tab)];
  const page =
    tab === "Settings"
      ? (ownPane(section)?.[1] ?? section)
      : run === null
        ? "Playthroughs"
        : tabLabel(tab);
  if (run !== null) return ["Playthroughs", run, page];
  if (tab !== "Settings") return [page];
  return [appPane(section) ? "App" : "Defaults", page];
}
