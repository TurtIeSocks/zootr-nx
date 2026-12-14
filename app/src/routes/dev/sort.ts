import type { ActorSort } from "@/stores/ui";

/** A position as the game sends it: a float it couldn't read is null. */
export type Pos = (number | null)[];

/** How far apart `a` and `b` are, or undefined when either isn't known. */
export function distance(a?: Pos, b?: Pos): number | undefined {
  if (!a || !b || a.length !== 3 || b.length !== 3) return undefined;
  if ([...a, ...b].some((n) => n === null)) return undefined;
  return Math.hypot(...a.map((n, i) => (n ?? 0) - (b[i] ?? 0)));
}

/** What a list sorts a row by. */
export interface SortKey {
  name: string;
  tag: string | null;
  distance?: number;
  /** Where Visibility puts it: lower first. */
  shown?: number;
}

const byName = (a: SortKey, b: SortKey) =>
  a.name.localeCompare(b.name) ||
  (a.tag ?? "").localeCompare(b.tag ?? "", undefined, { numeric: true });

/** `rows` by name then tag, or nearest first with the rows of unknown
 * distance after, by name. Visibility groups them by `shown` first, each
 * group nearest first. With no distance known, nearest is by name. */
export function sortRows<T>(
  rows: T[],
  by: ActorSort,
  key: (row: T) => SortKey,
): T[] {
  return rows
    .map((row) => ({ row, k: key(row) }))
    .sort(({ k: a }, { k: b }) => {
      if (by === "visibility") {
        const v = (a.shown ?? 0) - (b.shown ?? 0);
        if (v) return v;
      }
      if (by !== "az") {
        const far = (k: SortKey) => k.distance ?? Number.POSITIVE_INFINITY;
        const d = far(a) - far(b);
        if (d) return d;
      }
      return byName(a, b);
    })
    .map(({ row }) => row);
}

/** A list of actors as its component shows it: its rows in the picked
 * order. Or still reading, or why it couldn't be read. */
export type ActorView<R> =
  | { status: "ok"; rows: R[] }
  | { status: "loading" }
  | { status: "error"; error: string };
