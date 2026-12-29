import {
  type Cell,
  type IconSize,
  type Placement,
  type Section,
  TRACKER_COLUMNS,
} from "@/bindings";
import type { Options } from "@/stores/items";

/** Each section's title, as the grid and its toolbars show it. */
export const TITLES: Record<Section, string> = {
  Inventory: "Inventory",
  Trade: "Trade",
  Masks: "Masks",
  Equipment: "Equipment",
  Upgrades: "Upgrades",
  Quest: "Quest",
  Songs: "Songs",
  Stones: "Spiritual Stones",
  Medallions: "Medallions",
  Souls: "Souls",
  NpcSouls: "NPC Souls",
  EnemySouls: "Enemy Souls",
  DogSouls: "Dog Souls",
  DoorKeys: "Door Keys",
  Dungeons: "Dungeons",
  Bosses: "Bosses",
};

/** A section's own window is named for it: `section-Stones`. The backend
 * builds it from the tracker's `tauri.conf.json` entry with this label. */
export const SECTION_PREFIX = "section-";

/** The section a `section-<Section>` window shows, or null for a label that
 * isn't one. */
export const sectionOf = (label: string): Section | null => {
  const name = label.slice(SECTION_PREFIX.length);
  return label.startsWith(SECTION_PREFIX) && Object.hasOwn(TITLES, name)
    ? (name as Section)
    : null;
};

/** How a toolbar button changes a section's place or width. */
export type Move =
  "left" | "right" | "up" | "down" | "narrower" | "wider" | "hide" | "show";

/** The sections after one move, or null when that move can't go further.
 * `slots` caps how wide the section can get. */
export function move(
  sections: Placement[],
  section: Section,
  m: Move,
  slots: number,
): Placement[] | null {
  const at = sections.findIndex((p) => p.section === section);
  const p = sections[at];
  if (!p) return null;
  const set = (patch: Partial<Placement>) =>
    sections.map((o, i) => (i === at ? { ...o, ...patch } : o));
  // Up and down skip hidden sections, so every press shows a change.
  const column = sections.flatMap((o, i) =>
    o.column === p.column && (o.shown || i === at) ? [i] : [],
  );
  const k = column.indexOf(at);
  const swap = (to: number | undefined) =>
    to === undefined
      ? null
      : sections.map((o, i) =>
          i === at ? (sections[to] ?? o) : i === to ? p : o,
        );
  switch (m) {
    case "left":
      return p.column > 1 ? set({ column: p.column - 1 }) : null;
    case "right": {
      // Alone in the last column, a move right would show no change.
      const past = sections.some(
        (o, i) => i !== at && o.shown && o.column >= p.column,
      );
      return past && p.column < TRACKER_COLUMNS
        ? set({ column: p.column + 1 })
        : null;
    }
    case "up":
      return swap(column[k - 1]);
    case "down":
      return swap(column[k + 1]);
    case "narrower":
      return p.width > 1 ? set({ width: p.width - 1 }) : null;
    case "wider":
      return p.width < slots ? set({ width: p.width + 1 }) : null;
    case "hide":
      return set({ shown: false });
    case "show":
      return set({ shown: true });
  }
}

/** A tile's side in pixels, by size. */
export const PIXELS: Record<IconSize, number> = {
  Small: 32,
  Medium: 48,
  Large: 72,
};

/** The count badge's look, on a tile or as its own button. */
export const BADGE =
  "absolute -right-0.5 -bottom-0.5 inline-flex h-4 min-w-4.5 items-center justify-center rounded-xs bg-ink px-1 font-mono font-semibold text-[10.5px] text-surface leading-none";

/** The sections shown in each column, empty columns left out. */
export function columnsOf(sections: Placement[], count: number) {
  return Array.from({ length: count }, (_, i) => ({
    n: i + 1,
    shown: sections.filter((p) => p.shown && p.column === i + 1),
  })).filter((c) => c.shown.length > 0);
}

/** How much of the background a missing item's icon shows through, as
 * the faded icon did: an icon at 28% over the background looks the same
 * as the background at 72% over the icon. */
const FADE = 72;

/** The color laid over a missing item's icon: the user's, or the
 * background at {@link FADE}%, which looks like a faded icon. */
export const missingColor = ({
  missing,
  background,
}: Pick<Options, "missing" | "background">) =>
  missing ?? `color-mix(in srgb, ${background} ${FADE}%, transparent)`;

/** The faded look as hex, for the picker to start from: a hex background
 * at {@link FADE}% of its own opacity, any other background as it is. */
export const fadedHex = (background: string) => {
  const hex = /^(#[0-9a-f]{6})([0-9a-f]{2})?$/i.exec(background);
  if (!hex) return background;
  const alpha = hex[2] ? Number.parseInt(hex[2], 16) : 255;
  const faded = Math.round((FADE / 100) * alpha);
  return `${hex[1]}${faded.toString(16).padStart(2, "0")}`;
};

/** One section's cells, each with where it sits among all of them. */
export const inSection = (cells: Cell[], section: Section) =>
  cells.flatMap((cell, at) =>
    cell.section === section && !cell.hidden ? [{ cell, at }] : [],
  );

/** Whether the seed has none of `section`: it has cells and every one is
 * hidden, as the boss souls are in a seed that doesn't shuffle them. */
export const unused = (cells: Cell[], section: Section) => {
  let any = false;
  for (const cell of cells) {
    if (cell.section !== section) continue;
    if (!cell.hidden) return false;
    any = true;
  }
  return any;
};

/** How many cells {@link inSection} lists for `section`, counted without
 * building the list. For a selector that runs on every write. */
export const slotsIn = (cells: Cell[], section: Section) => {
  let n = 0;
  for (const cell of cells) if (cell.section === section && !cell.hidden) n++;
  return n;
};
