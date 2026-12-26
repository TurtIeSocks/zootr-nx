import type {
  CheckStatus,
  PlandoCheck,
  PlandoItem,
  PlandoOptions,
  Row,
  Spot,
} from "@/bindings";
import { sameEntries } from "@/lib/api";
import { type Change, savedSets, without } from "@/lib/saved-sets";

/** One plando: chest hash to the item actor it must hold. */
export type Plando = Record<string, string>;

/** `rows` by their `label`, made unique: a repeat gets `(2)`, `(3)` and
 * so on. */
function unique<T>(rows: T[], label: (row: T) => string): Map<string, T> {
  const seen = new Map<string, number>();
  const out = new Map<string, T>();
  for (const row of rows) {
    const base = label(row);
    const n = (seen.get(base) ?? 0) + 1;
    seen.set(base, n);
    out.set(n === 1 ? base : `${base} (${n})`, row);
  }
  return out;
}

/** Each check by the label its picker shows, `Area: Place`. */
export const checkLabels = (checks: PlandoCheck[]) =>
  unique(checks, (c) => `${c.area}: ${c.place}`);

/** Each item by the label its picker shows, its name. Items that share a
 * name give the same thing (a chest's Blue Rupee and a loose one), so the
 * first stands for them all. */
export const itemLabels = (items: PlandoItem[]) => {
  const out = new Map<string, PlandoItem>();
  for (const i of items) if (!out.has(i.name)) out.set(i.name, i);
  return out;
};

/** What an item is found by: its name, and a progressive line's levels. */
export const itemText = (item: PlandoItem) =>
  [item.name, ...item.levels].join(" ");

/** A progressive line's levels as its tip lists them, lowest first. */
export const levelsTip = (item: PlandoItem) =>
  item.levels.length > 0 ? item.levels.join(" → ") : undefined;

/** Whether two plandos pin the same items, whatever order their keys came
 * in. */
export const samePins = (a: Plando, b: Plando) => sameEntries(a, b);

/** The saved plando the draft matches, whether it holds unsaved pins, and
 * the changes that load, keep and drop saved plandos. */
export const { savedAs, unsaved, load, saveAs, remove } = savedSets("place");

/** Pins `item` to the check `hash` in the draft, replacing what it held. */
export const place =
  (hash: string, item: string): Change =>
  (c) => ({ place: { ...c.place, [hash]: item } });

/** Frees the check `hash` in the draft. */
export const unplace =
  (hash: string): Change =>
  (c) => ({ place: without(c.place, hash) });

/** The map's rows for the draft `plando`, one per check `options` lists
 * that has a spot: a pinned check done, with its item's art, a free one in
 * logic, and one the settings don't deal unknown to logic. Each takes its picker's
 * place name. */
export function plandoRows(
  spots: Spot[],
  options: PlandoOptions,
  plando: Plando,
): Row[] {
  const spotOf = new Map(spots.map((s) => [s.hash, s]));
  const items = new Map(options.items.map((i) => [i.actor, i]));
  return options.checks.flatMap((check) => {
    const spot = spotOf.get(check.hash);
    if (!spot) return [];
    const actor = plando[check.hash];
    const item = actor === undefined ? undefined : items.get(actor);
    const status: CheckStatus =
      actor !== undefined ? "done" : check.needs ? "unknown" : "in_logic";
    const pinned =
      actor === undefined
        ? {}
        : { item: actor, item_name: item?.name ?? actor };
    return [
      {
        spot: { ...spot, ...pinned },
        checked: actor !== undefined,
        known: false,
        tracked: false,
        flag: null,
        label: check.place,
        mark: null,
        status,
        age: null,
        first: null,
        by: null,
        ticked: null,
        hint: null,
        got: item?.got ?? null,
        unshuffled: false,
      },
    ];
  });
}
