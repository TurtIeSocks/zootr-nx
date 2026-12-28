import type {
  Elsewhere,
  HintRead,
  HintReadEvent,
  HintSource,
  Row,
} from "@/bindings";
import { keep } from "@/lib/api";
import { areaOf } from "@/lib/checks/rows";

/** The key a hint takes where a check takes its hash: the map's picked
 * and hovered mark, and its pin's `data-pin`. */
export const hintKey = (name: string) => `hint:${name}`;

/** The hint a key names, by its stone or teller, if it names one. */
export const hintOf = (key: string | null) =>
  key?.startsWith("hint:") ? key.slice("hint:".length) : null;

/** One thing a read hint says. */
export function saidText({ area, place, item, way }: HintRead) {
  if (way) return `${area} to ${way.vanilla} leads to ${way.to}`;

  return item
    ? `${place ? `${place} in ${area}` : area} hides ${item}`
    : `${area} hides nothing you need`;
}

/** `hints` with the one the game told, `name`, read and showing what it
 * `says`. */
export const readInGame = (
  hints: HintSource[],
  { name, says }: HintReadEvent,
) =>
  hints.map((h) =>
    h.name === name ? { ...h, read: true, game: true, says } : h,
  );

/** A read hint at an area: its item, and whether Link holds it yet. */
export interface AreaHint {
  /** The area the hint names. */
  area: string;
  /** Empty for an area that hides nothing Link needs, as the hint's is. */
  item: string;
  done: boolean;
}

/** What the read hints say by the area their check is listed under, each
 * spot once: stones repeat hints, and a teller may name a stone's. A hint
 * names the pause map's area, Lake Hylia, where the check may be listed
 * under a bigger one, Hyrule Field. One that names no check goes by its
 * area's folder.
 * A hint is done once its spot is checked. An area whose hints read as they
 * did in `last` keeps last's list, so nothing reading it redraws. */
export function hintsByArea(
  hints: HintSource[],
  rows: Row[],
  last: Record<string, AreaHint[]> = {},
) {
  const byHash = new Map(rows.map((r) => [r.spot.hash, r]));
  const byFolder = new Map(rows.map((r) => [r.spot.area, areaOf(r)]));
  const seen = new Set<string>();
  const out = new Map<string, AreaHint[]>();
  for (const said of hints.flatMap((h) => h.says ?? [])) {
    if (said.way) continue;
    const row = said.hash ? byHash.get(said.hash) : undefined;
    const area = row ? areaOf(row) : (byFolder.get(said.folder) ?? said.area);
    const key = said.hash ?? `${said.area} ${said.item}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const there = out.get(area) ?? [];
    there.push({ area: said.area, item: said.item, done: !!row?.checked });
    out.set(area, there);
  }
  return Object.fromEntries(
    [...out].map(([area, there]) => [area, keep(there)(last[area] ?? [])]),
  );
}

/** The item each check holds, by hash, where a read special hint names the
 * check (a cursed son's reward, the Mask Shop's). A stone's never counts. */
export const heldByCheck = (hints: HintSource[]): Record<string, string> =>
  Object.fromEntries(
    hints
      .filter((h) => h.kind === "special")
      .flatMap((h) => h.says ?? [])
      .flatMap((s) => (s.hash && s.place ? [[s.hash, s.item]] : [])),
  );

/** What a check a hint names holds: "Holds the Bow", "Holds Din's Fire". */
export const heldText = (item: string) =>
  `Holds ${item.includes("'s ") ? "" : "the "}${item}`;

/** Elsewhere's rows in the order shown: those not found yet first. */
export const unfoundFirst = (rows: Elsewhere[]) =>
  [...rows].sort((a, b) => Number(a.found) - Number(b.found));
