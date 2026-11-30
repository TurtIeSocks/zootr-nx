import type {
  Elsewhere,
  Row,
  Stone,
  StoneRead,
  StoneReadEvent,
} from "@/bindings";

/** The key a stone takes where a check takes its hash: the map's picked
 * and hovered mark, and its pin's `data-pin`. */
export const stoneKey = (name: string) => `stone:${name}`;

/** The stone a key names, if it names one. */
export const stoneOf = (key: string | null) =>
  key?.startsWith("stone:") ? key.slice("stone:".length) : null;

/** What a read stone says. */
export const stoneText = ({ area, item }: StoneRead) => `${area} hides ${item}`;

/** `stones` with the one the game read, `name`, read and showing `hint`. */
export const readInGame = (stones: Stone[], { name, hint }: StoneReadEvent) =>
  stones.map((s) =>
    s.name === name ? { ...s, read: true, game: true, hint } : s,
  );

/** A read hint at an area: its item, and whether Link holds it yet. */
export interface AreaHint {
  item: string;
  done: boolean;
}

/** The read stones' hints at the area named `area`, each once: stones
 * repeat hints. A hint is done once its spot is checked. */
export function areaHints(stones: Stone[], rows: Row[], area: string) {
  const checked = new Set(
    rows.filter((r) => r.checked).map((r) => r.spot.hash),
  );
  const seen = new Set<string>();
  const out: AreaHint[] = [];
  for (const { hint } of stones) {
    if (!hint || hint.area !== area) continue;
    const key = hint.hash ?? hint.item;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ item: hint.item, done: !!hint.hash && checked.has(hint.hash) });
  }
  return out;
}

/** Elsewhere's rows in the order shown: those not found yet first. */
export const unfoundFirst = (rows: Elsewhere[]) =>
  [...rows].sort((a, b) => Number(a.found) - Number(b.found));
