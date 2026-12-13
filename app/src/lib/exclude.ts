import type { PlandoCheck } from "@/bindings";
import { hasAll, words } from "@/lib/matching";
import type { Change } from "@/lib/saved-sets";

/** A check the exclusion list can hold: one the settings deal that has a
 * stable name, which the list keeps it by. */
export interface Listed {
  name: string;
  area: string;
  /** What the check is called under its area. */
  place: string;
}

/** The checks of `checks` the list can hold, in the order given. A check
 * one more setting would deal can't be picked yet, and one with no stable
 * name has nothing to be kept by. */
export const listable = (checks: PlandoCheck[]): Listed[] =>
  checks.flatMap((c) =>
    c.name && !c.needs ? [{ name: c.name, area: c.area, place: c.place }] : [],
  );

/** One area's checks. */
export interface AreaChecks {
  area: string;
  checks: Listed[];
}

/** `checks` grouped by area, areas in the order they first appear. */
export function byArea(checks: Listed[]): AreaChecks[] {
  const areas = new Map<string, Listed[]>();
  for (const c of checks) {
    const kept = areas.get(c.area);
    if (kept) kept.push(c);
    else areas.set(c.area, [c]);
  }
  return [...areas].map(([area, checks]) => ({ area, checks }));
}

/** The checks whose area, place or name holds every word of `query`, any
 * case and any order. A blank query shows them all. */
export function filtered(checks: Listed[], query: string): Listed[] {
  const ws = words(query);
  if (ws.length === 0) return checks;
  return checks.filter((c) => hasAll(`${c.area} ${c.place} ${c.name}`, ws));
}

/** `names` once each, sorted: how the draft keeps the list, so a list
 * grouped by area makes a shorter share code. */
const tidy = (names: Iterable<string>) => [...new Set(names)].sort();

/** The draft's list with `names` added. */
export const exclude =
  (names: string[]): Change =>
  (c) => ({ exclude: tidy([...c.exclude, ...names]) });

/** The draft's list without `names`. */
export const include =
  (names: string[]): Change =>
  (c) => {
    const gone = new Set(names);
    return { exclude: c.exclude.filter((n) => !gone.has(n)) };
  };
