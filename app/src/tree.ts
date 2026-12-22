/** What a node is in the app. A group only holds other nodes: it has no
 * page and no index of its own. */
export type Kind = "window" | "tab" | "pane" | "part" | "group";

/** A folder a person can name. */
export interface Node {
  /** What the app calls it. */
  label: string;
  kind: Kind;
  /** The nameable folders inside it, by folder name. */
  children?: Record<string, Node>;
}

/** The app's folders a person can name (a window, a tab, a pane, a named
 * part), keyed by folder name under `src/routes`. A folder's files are its
 * private pieces and aren't listed. A new folder goes here first:
 * `tree.test.ts` holds the folders under `src/routes` to it. */
export const TREE = {
  dev: {
    label: "Dev",
    kind: "window",
    children: {
      header: { label: "Header", kind: "part" },
      "warp-tab": { label: "Warp", kind: "tab" },
      "actors-tab": { label: "Actors", kind: "tab" },
      "items-tab": { label: "Items", kind: "tab" },
      "values-tab": { label: "Values", kind: "tab" },
      "measure-tab": { label: "Measure", kind: "tab" },
      "tests-tab": { label: "Tests", kind: "tab" },
    },
  },
  timeline: { label: "Timeline", kind: "tab" },
  checks: { label: "Checks", kind: "tab" },
  "map-tab": { label: "Map", kind: "tab" },
  "dev-map": { label: "Dev map", kind: "tab" },
  "agent-runs": { label: "Agent runs", kind: "tab" },
  items: { label: "Items", kind: "tab" },
  live: { label: "Live", kind: "tab" },
  spoiler: { label: "Spoiler Log", kind: "tab" },
  save: { label: "Save Editor", kind: "tab" },
  playthroughs: { label: "Playthroughs", kind: "tab" },
  play: { label: "Play", kind: "tab" },
  settings: {
    label: "Settings",
    kind: "tab",
    children: {
      audio: { label: "Audio", kind: "pane" },
      colors: { label: "Colors", kind: "pane" },
      "goal-builder": { label: "Goal builder", kind: "part" },
      logs: { label: "Logs", kind: "pane" },
    },
  },
  "pop-out": {
    label: "Pop-out windows",
    kind: "group",
    children: {
      "tracker-window": { label: "Tracker", kind: "window" },
      "section-window": { label: "Tracker section", kind: "window" },
      "map-window": { label: "Minimap", kind: "window" },
      "drawer-window": { label: "Minimap drawer", kind: "window" },
    },
  },
} as const satisfies Record<string, Node>;

/** The features, by folder name under `src/features`: what
 * more than one route shows. Nobody navigates to one, so it has no label
 * and no node. */
export const FEATURES: readonly string[] = [
  "check-info",
  "generate",
  "items-editor",
  "map-view",
  "measure",
  "onboarding",
  "runs",
  "targets",
  "tracker",
  "update",
  "window-frame",
];

type Children<N> = N extends { children: infer C } ? C : never;

/** The ids of a node's tabs: each tab folder's name without its `-tab`. */
export type TabOf<N> = {
  [K in keyof Children<N>]: Children<N>[K] extends { kind: "tab" }
    ? K extends `${infer Id}-tab`
      ? Id
      : never
    : never;
}[keyof Children<N>];

/** A node's tabs, in the tree's order. */
export function tabsOf<N extends Node>(
  node: N,
): { id: TabOf<N>; label: string }[] {
  return Object.entries(node.children ?? {})
    .filter(([, child]) => child.kind === "tab")
    .map(([folder, child]) => ({
      id: folder.replace(/-tab$/, "") as TabOf<N>,
      label: child.label,
    }));
}
