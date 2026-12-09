import {
  Bug,
  CircleStop,
  History,
  ListChecks,
  type LucideIcon,
  Play,
  RefreshCw,
  Sparkles,
  SunMoon,
} from "lucide-react";
import type { Row, RunRow, SettingDef, Summary } from "@/bindings";
import { areaOf, areas, type Filter, placeOf } from "@/checks/rows";
import type { PaletteItem } from "@/components/palette/palette";
import { GROUP_HELP, TOPICS, type Topic } from "@/help/topics";
import { nameOf } from "@/lib/format";
import { hasAll, words } from "@/lib/matching";
import { drawTo, HISTORY_SHOWS } from "@/play/history-filter";
import { APP_FIELDS, MOD_FIELDS } from "@/settings/app-fields";
import { untested } from "@/settings/setting";
import { ADVANCED_FIELDS, FIELDS, shown } from "@/settings/targets-draft";
import { reveal, revealSetting, rowId } from "@/shell/find/reveal";
import { lists } from "@/shell/mode";
import {
  type Block,
  groupIcon,
  type Mode,
  ownPane,
  PLAY_FOLDERS,
  type Section,
  SIDEBAR,
  shows,
  TAB_ICONS,
  tabLabel,
} from "@/shell/nav";
import { go, type Place } from "@/stores/shell";
import { type Found, useUi } from "@/stores/ui";

/** The search's groups, in the order they list. */
export const GROUPS = [
  { id: "pages", title: "Pages" },
  { id: "settings", title: "Settings" },
  { id: "actions", title: "Actions" },
  { id: "seeds", title: "Seeds" },
  { id: "checks", title: "Checks" },
] as const;

/** A group's id. */
export type FindGroup = (typeof GROUPS)[number]["id"];

/** One result: what the palette shows, and what opening it does. A run
 * that returns a promise keeps the palette open, saying `pending`, and
 * shows the words it settles with, or closes on none. */
export interface Hit extends PaletteItem {
  /** Its own group, or "recent" while it lists as a recent pick. */
  group: FindGroup | "recent";
  /** Its own group and a key stable across launches: the recent picks
   * keep it. */
  found: Found;
  /** More words it matches on, not shown. */
  words?: string;
  /** Why it can't run now, shown in place of its line. */
  why?: string;
  pending?: string;
  // biome-ignore lint/suspicious/noConfusingVoidType: most runs return nothing; one that returns a promise keeps the palette open
  run: () => void | Promise<string | undefined>;
}

/** What a source says of a hit. `hit()` fills in the rest. */
type HitInput = Omit<Hit, "id" | "muted" | "found" | "group"> & {
  group: FindGroup;
  key: string;
};

/** A hit, its id and greying from its group, key and `why`. */
const hit = ({ group, key, ...h }: HitInput): Hit => ({
  ...h,
  group,
  found: { group, key },
  id: `${group}:${key}`,
  body: h.why || h.body,
  muted: !!h.why,
});

/** The words a topic says, as one line. */
const said = (t: Topic) => t.body.join(" ");

/** Whether two places are the same page. */
const samePlace = (a: Place, b: Place) =>
  "section" in a
    ? "section" in b && a.section === b.section
    : "tab" in b && a.tab === b.tab && a.folder === b.folder;

/** The topics that sit on `place`. */
const topicsAt = (place: Place) =>
  Object.values(TOPICS as Record<string, Topic>).filter(
    (t) => t.at && samePlace(t.at, place),
  );

/** A page's hit: its first topic as its line, and every topic there
 * matched on. */
function page(
  key: string,
  place: Place,
  trail: string[],
  title: string,
  icon: LucideIcon,
  topics: Topic[] = topicsAt(place),
): Hit {
  return hit({
    group: "pages",
    key,
    trail,
    title,
    icon,
    body: topics[0] && said(topics[0]),
    words: topics.map(said).join(" "),
    run: () => go(place),
  });
}

/** What leads a page's trail in a block: Global for the defaults' blocks,
 * the block's own title for the rest, nothing for the run's views. */
const trailOf = (b: Block) =>
  b.global ? ["Global"] : b.title && b.title !== "This Run" ? [b.title] : [];

/** Every page the sidebar shows in `mode`, in its order: the tabs and, after
 * Play inside a run, its folders, the own panes and the schema's groups. */
export function pages(groups: string[], devTools: boolean, mode: Mode): Hit[] {
  const inRun = mode !== "outside";
  return SIDEBAR[mode].flatMap((block) => {
    const trail = trailOf(block);
    return block.entries.flatMap((entry): Hit[] => {
      if (entry === "groups")
        return groups.map((g) =>
          page(
            g,
            { section: g },
            trail,
            g,
            groupIcon(g),
            GROUP_HELP[g] ? [GROUP_HELP[g]] : [],
          ),
        );
      if ("tab" in entry) {
        const { tab } = entry;
        const label = entry.label ?? tabLabel(tab);
        const hit = page(
          tab,
          { tab },
          trail,
          label,
          entry.icon ?? TAB_ICONS[tab],
        );
        return tab === "Play" && inRun ? [hit, ...folders()] : [hit];
      }
      const pane = ownPane(entry.section);
      if (!pane || !shows(entry.section, devTools)) return [];
      const [section, label, icon] = pane;
      return [page(section, { section }, trail, label, icon)];
    });
  });
}

/** Play's folders, as pages. */
const folders = () =>
  Object.entries(PLAY_FOLDERS).map(([folder, { label, icon }]) =>
    page(
      `Play/${folder}`,
      { tab: "Play", folder: folder as keyof typeof PLAY_FOLDERS },
      ["Play"],
      label,
      icon,
    ),
  );

/** Goes to `place`, then reveals the control `id`. */
const goReveal = (place: Place, id: string) => () => {
  go(place);
  reveal(id);
};

/** A field's help topic, as its line. */
const topicText = (id: keyof typeof TOPICS | undefined) =>
  id && said(TOPICS[id]);

/** Every setting `mode`'s sidebar has a page for: the schema's, by group,
 * and the app's own fields outside a run. */
export function settings(
  schema: SettingDef[],
  devTools: boolean,
  mode: Mode,
): Hit[] {
  const icon = (section: Section) => ownPane(section)?.[2] ?? ListChecks;
  const app = lists(mode, "settings");
  const mods = lists(mode, "mods");
  return [
    ...schema
      .filter((d) => lists(mode, d.group) && (devTools || !d.experimental))
      .map((d) =>
        hit({
          group: "settings",
          key: d.id,
          trail: [mode === "outside" ? "Global" : "Randomizer", d.group],
          title: d.label,
          icon: groupIcon(d.group),
          body: untested(d.description)[1],
          run: () => revealSetting(d),
        }),
      ),
    ...Object.values(app ? APP_FIELDS : {}).map((f) =>
      hit({
        group: "settings",
        key: f.id,
        trail: ["App", "Settings"],
        title: f.label,
        icon: icon("settings"),
        body: ("help" in f && topicText(f.help)) || f.description,
        run: goReveal({ section: "settings" }, f.id),
      }),
    ),
    ...Object.values(mods ? MOD_FIELDS : {}).map((f) =>
      hit({
        group: "settings",
        key: f.id,
        trail: [mode === "outside" ? "Global" : "Randomizer", "Mods"],
        title: f.label,
        icon: icon("mods"),
        body: f.description,
        run: goReveal({ section: "mods" }, f.id),
      }),
    ),
    // The first target's card stands for them all.
    ...shown(app ? [...FIELDS, ...ADVANCED_FIELDS] : [], devTools).map((f) =>
      hit({
        group: "settings",
        key: `target/${f.key}`,
        trail: ["App", "Targets"],
        title: f.label,
        icon: icon("targets"),
        body: topicText(f.help) || f.hint,
        run: goReveal({ section: "targets" }, `0-${f.key}`),
      }),
    ),
  ];
}

/** Opens History with `entry` showing, then reveals its row. */
function openSeed(entry: Summary) {
  if (!HISTORY_SHOWS[useUi.getPath("play.history")](entry))
    useUi.setPath("play.history", "all");
  drawTo(entry.id);
  go({ tab: "Play", folder: "history" });
  reveal(rowId.seed(entry.id));
}

/** Every seed in History, by its name and note. */
export function seeds(entries: Summary[]): Hit[] {
  return entries.map((e) =>
    hit({
      group: "seeds",
      key: String(e.id),
      trail: ["History"],
      title: nameOf(e) || `Seed ${e.seed}`,
      icon: History,
      body: [`#${e.id}`, e.label.note].filter(Boolean).join(" · "),
      run: () => openSeed(e),
    }),
  );
}

/** Opens Checks with `row` showing, then reveals it. */
function openCheck(rows: Row[], row: Row) {
  const query = useUi.getPath("checks.query");
  const filter: Filter = useUi.getPath("checks.filter");
  if (!areas(rows, query, filter).some((a) => a.rows.includes(row))) {
    useUi.setPath("checks.query", "");
    useUi.setPath("checks.filter", "all");
  }
  go({ tab: "Checks" });
  reveal(rowId.check(row.spot.hash));
}

/** Every check of the installed seed, by its place and the user's label. */
export function checks(rows: Row[]): Hit[] {
  return rows.map((r) =>
    hit({
      group: "checks",
      key: r.spot.hash,
      trail: ["Checks", areaOf(r)],
      title: placeOf(r),
      icon: ListChecks,
      body: r.label ? `your label: ${r.label}` : undefined,
      run: () => openCheck(rows, r),
    }),
  );
}

/** What the actions read: each one's block, or "" when it can run. */
export interface ActionState {
  /** The playthrough open, whose seed Generate builds and Play starts. */
  run?: RunRow;
  /** Why nothing can be installed. */
  blocked: string;
  generating: boolean;
  /** Another action is under way. */
  busy: boolean;
  /** Why Play can't start the run's target. */
  cantPlay: string;
  /** Its game lacks the installed hook patch: Play asks on its page. */
  stale: boolean;
  theme: string;
  generate: () => void;
  stop: () => void;
  play: () => Promise<string | undefined>;
  nextTheme: () => void;
  checkNow: () => Promise<string>;
  /** Developer Tools are on: the map's dev mode is offered. */
  devTools: boolean;
  /** The map's dev mode is on in this window. */
  mapDev: boolean;
  toggleMapDev: () => void;
}

/** Generate, Stop and Play: what the open playthrough can do, by its
 * state. */
function runActions(s: ActionState, run: RunRow): Hit[] {
  const toPlay = () => go({ tab: "Play", folder: "standard" });
  const waiting = s.generating
    ? "A seed is generating"
    : s.busy && "Waiting for the last action to finish";
  const { state } = run;
  return [
    ...(state === "started"
      ? []
      : [
          hit({
            group: "actions",
            key: "generate",
            trail: ["Action"],
            title: state === "new" ? "Generate" : "Generate Again",
            icon: Sparkles,
            body: "Builds this playthrough's seed and installs it",
            why: waiting || s.blocked,
            run: () => {
              s.generate();
              toPlay();
            },
          }),
        ]),
    ...(s.generating
      ? [
          hit({
            group: "actions",
            key: "stop",
            trail: ["Action"],
            title: "Stop Generating",
            icon: CircleStop,
            body: "Stops the seed being built",
            run: s.stop,
          }),
        ]
      : []),
    ...(state === "new"
      ? []
      : [
          hit({
            group: "actions",
            key: "play",
            trail: ["Action"],
            title: "Play",
            icon: Play,
            body: s.stale
              ? "Its game needs a rebuild first: opens Play to ask"
              : `Starts ${run.run.target}`,
            why: s.cantPlay,
            pending: "Starting…",
            run: s.stale ? toPlay : s.play,
          }),
        ]),
  ];
}

/** The app's actions, each what its button does, under its button's
 * blocks. */
export function actions(s: ActionState): Hit[] {
  return [
    ...(s.run ? runActions(s, s.run) : []),
    hit({
      group: "actions",
      key: "theme",
      trail: ["Action"],
      title: "Toggle Theme",
      icon: SunMoon,
      body: `Theme: ${s.theme}`,
      run: s.nextTheme,
    }),
    hit({
      group: "actions",
      key: "update",
      trail: ["Action"],
      title: "Check for Updates",
      icon: RefreshCw,
      body: "Asks GitHub for the latest release now",
      pending: "Checking…",
      run: s.checkNow,
    }),
    ...(s.devTools
      ? [
          hit({
            group: "actions",
            key: "map-dev",
            trail: ["Action"],
            title: "Map dev mode",
            icon: Bug,
            body: s.mapDev
              ? "On: the map shows every check. Turns it off"
              : "Shows every check on the map, whatever the seed",
            run: () => {
              s.toggleMapDev();
              if (!s.mapDev) go({ tab: "Map" });
            },
          }),
        ]
      : []),
  ];
}

/** Every word a hit matches on. */
const text = (h: Hit) =>
  [...(h.trail ?? []), h.title, h.body ?? "", h.words ?? ""].join(" ");

/** The hits holding every word of `query`. In each group, those whose
 * title holds them all come first. */
export function search(hits: Hit[], query: string): Hit[] {
  const ws = words(query);
  if (ws.length === 0) return [];
  const found = hits.filter((h) => hasAll(text(h), ws));
  const titled = (h: Hit) => (hasAll(h.title, ws) ? 0 : 1);
  return found.sort((a, b) => titled(a) - titled(b));
}

/** The recent picks still there, newest first, as hits of the "recent"
 * group. */
export function recents(hits: Hit[], recent: Found[]): Hit[] {
  return recent.flatMap(({ group, key }) => {
    const h = hits.find((x) => x.found.group === group && x.found.key === key);
    return h ? [{ ...h, id: `recent:${h.id}`, group: "recent" as const }] : [];
  });
}
