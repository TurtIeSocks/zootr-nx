import type { Cell, Placement, Section, StatusGroup } from "@/bindings";
import { PIXELS } from "@/lib/items/layout";

/** The editor's tiles, a fixed size on the page's own surface. */
export const SIZE = PIXELS.Medium;
export const INK = "text-ink";

/** The item columns, top to bottom, sized to come out about as tall as
 * each other. They sit side by side where there's room, else stacked. The
 * starting inventory hides the Stones and Medallions, and only the goal
 * builder has Bosses. */
export const MAIN: Section[][] = [
  [
    "Equipment",
    "Inventory",
    "Songs",
    "Stones",
    "Medallions",
    "NpcSouls",
  ],
  [
    "Upgrades",
    "Quest",
    "Trade",
    "Masks",
    "DogSouls",
    "Bosses",
    "Souls",
    "EnemySouls",
    "DoorKeys",
  ],
];

/** Tall enough to take a column alone, kept on the right at any width. */
export const SIDE: Section[] = ["Dungeons"];

/** The panel's groups, in order. */
export const GROUPS: StatusGroup[] = ["Meters", "Gear", "Age", "Counters"];

/** The cells with any label that repeats numbered in order ("Bottle 1",
 * "Bottle 2"), so each tile's button has a name of its own. */
export function numbered(cells: Cell[]): Cell[] {
  const total = new Map<string, number>();
  for (const { label } of cells) total.set(label, (total.get(label) ?? 0) + 1);
  const seen = new Map<string, number>();
  return cells.map((cell) => {
    if ((total.get(cell.label) ?? 0) < 2) return cell;
    const n = (seen.get(cell.label) ?? 0) + 1;
    seen.set(cell.label, n);
    return { ...cell, label: `${cell.label} ${n}` };
  });
}

/** The shown sections by {@link MAIN}, any it and {@link SIDE} miss in
 * the first. */
export function main(sections: Placement[]): Placement[][] {
  const shown = sections.filter((p) => p.shown);
  const out = MAIN.map((names) =>
    names.flatMap((name) => shown.filter((p) => p.section === name)),
  );
  const placed = new Set([...MAIN.flat(), ...SIDE]);
  out[0]?.push(...shown.filter((p) => !placed.has(p.section)));

  return out.filter((column) => column.length > 0);
}
