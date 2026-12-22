import type {
  Elsewhere,
  Row,
  Stone,
  StoneRead,
  StoneReadEvent,
} from "@/bindings";
import { keep } from "@/lib/api";
import { areaOf } from "@/lib/checks/rows";

/** The key a stone takes where a check takes its hash: the map's picked
 * and hovered mark, and its pin's `data-pin`. */
export const stoneKey = (name: string) => `stone:${name}`;

/** The stone a key names, if it names one. */
export const stoneOf = (key: string | null) =>
  key?.startsWith("stone:") ? key.slice("stone:".length) : null;

/** What a read stone says. */
export function stoneText({ area, place, item, way }: StoneRead) {
  if (way) return `${area} to ${way.vanilla} leads to ${way.to}`;

  return item
    ? `${place ? `${place} in ${area}` : area} hides ${item}`
    : `${area} hides nothing you need`;
}

/** `stones` with the one the game read, `name`, read and showing `hint`. */
export const readInGame = (stones: Stone[], { name, hint }: StoneReadEvent) =>
  stones.map((s) =>
    s.name === name ? { ...s, read: true, game: true, hint } : s,
  );

/** A read hint at an area: its item, and whether Link holds it yet. */
export interface AreaHint {
  /** The area the stone names. */
  area: string;
  /** Empty for an area that hides nothing Link needs, as the stone's is. */
  item: string;
  done: boolean;
}

/** The read stones' hints by the area their check is listed under, each
 * once: stones repeat hints. A stone names the pause map's area, Lake
 * Hylia, where the check may be listed under a bigger one, Hyrule Field.
 * One that names no check goes by its area's folder.
 * A hint is done once its spot is checked. An area whose hints read as they
 * did in `last` keeps last's list, so nothing reading it redraws. */
export function hintsByArea(
  stones: Stone[],
  rows: Row[],
  last: Record<string, AreaHint[]> = {},
) {
  const byHash = new Map(rows.map((r) => [r.spot.hash, r]));
  const byFolder = new Map(rows.map((r) => [r.spot.area, areaOf(r)]));
  const seen = new Set<string>();
  const out = new Map<string, AreaHint[]>();
  for (const { hint } of stones) {
    if (!hint || hint.way) continue;
    const row = hint.hash ? byHash.get(hint.hash) : undefined;
    const area = row ? areaOf(row) : (byFolder.get(hint.folder) ?? hint.area);
    const key = `${hint.area} ${hint.hash ?? hint.item}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const hints = out.get(area) ?? [];
    hints.push({ area: hint.area, item: hint.item, done: !!row?.checked });
    out.set(area, hints);
  }
  return Object.fromEntries(
    [...out].map(([area, hints]) => [area, keep(hints)(last[area] ?? [])]),
  );
}

/** Elsewhere's rows in the order shown: those not found yet first. */
export const unfoundFirst = (rows: Elsewhere[]) =>
  [...rows].sort((a, b) => Number(a.found) - Number(b.found));
