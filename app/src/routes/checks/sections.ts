import type { DoorRow, Elsewhere, Nearby, Row, Stone } from "@/bindings";
import type { Foldable } from "@/lib/checks/folds";
import { byNearest, useNearby } from "@/lib/checks/nearby";
import {
  type Area,
  areas,
  type Counts,
  type Filter,
  type KnownFilter,
} from "@/lib/checks/rows";
import { stoneText, unfoundFirst } from "@/lib/checks/stones";
import { KINDS } from "@/routes/checks/doors";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** One row of the list, of whichever kind. */
export type Item =
  | { kind: "check"; row: Row }
  | { kind: "door"; door: DoorRow }
  | { kind: "stone"; stone: Stone }
  | { kind: "elsewhere"; row: Elsewhere };

/** A heading and the rows under it, which it folds away. */
export interface Section extends Foldable {
  /** An area's checks, which Option-click folds together and a search
   * opens. */
  area: boolean;
  /** What its heading cell shows: the name and the counts. */
  name: string;
  done: number;
  total: number;
  /** How its checks stand now, for an area. */
  counts?: Counts;
  items: Item[];
}

/** The shuffled doors, a section per kind. None when none shuffle. */
const doorSections = (doors: DoorRow[]): Section[] =>
  KINDS.flatMap(([kind, name]) => {
    const of = doors.filter((d) => d.kind === kind);
    if (of.length === 0) return [];
    return [
      {
        key: `doors ${kind}`,
        byDefault: false,
        area: false,
        name,
        done: of.filter((d) => d.found).length,
        total: of.length,
        items: of.map((door) => ({ kind: "door", door })),
      },
    ];
  });

/** What a filter keeps of the stones and Link's items elsewhere, by
 * whether each is done (read, found): Remaining what isn't, Have what is.
 * Neither has a logic status or a mark, so Available and Marked keep
 * none. */
const keepsDone = (filter: Filter) => (done: boolean) =>
  filter === "all" ||
  (filter === "remaining" && !done) ||
  (filter === "have" && done);

/** Whether any of `fields` holds the search. */
const matches = (query: string, ...fields: string[]) => {
  const q = query.trim().toLowerCase();
  return fields.some((f) => f.toLowerCase().includes(q));
};

/** The gossip stones the filter and search keep, by where each stands,
 * folded until opened. None in a seed without stone hints, or when none
 * are kept. */
const stoneSection = (
  stones: Stone[],
  filter: Filter,
  query: string,
): Section[] => {
  const keep = keepsDone(filter);
  const kept = stones
    .filter((s) => keep(s.read))
    .filter((s) => matches(query, s.map, s.hint ? stoneText(s.hint) : ""))
    .sort((a, b) => a.map.localeCompare(b.map));
  if (kept.length === 0) return [];
  return [
    {
      key: "stones",
      byDefault: true,
      area: false,
      name: "Gossip stones",
      done: stones.filter((s) => s.read).length,
      total: stones.length,
      items: kept.map((stone) => ({ kind: "stone", stone })),
    },
  ];
};

/** The room's hints at Link's items in other worlds the filter and search
 * keep. None until there are any, or when none are kept. */
const elsewhereSection = (
  elsewhere: Elsewhere[],
  filter: Filter,
  query: string,
): Section[] => {
  const keep = keepsDone(filter);
  const kept = elsewhere
    .filter((e) => keep(e.found))
    .filter((e) => matches(query, e.item, e.player, e.location));
  if (kept.length === 0) return [];
  return [
    {
      key: "elsewhere",
      byDefault: false,
      area: false,
      name: "Your items elsewhere",
      done: elsewhere.filter((e) => e.found).length,
      total: elsewhere.length,
      items: unfoundFirst(kept).map((row) => ({ kind: "elsewhere", row })),
    },
  ];
};

/** An area's heading, with its count, over its checks. */
const areaSection = (area: Area): Section => ({
  key: `area ${area.name}`,
  byDefault: false,
  area: true,
  name: area.name,
  done: area.done,
  total: area.total,
  counts: area.counts,
  items: area.rows.map((row) => ({ kind: "check", row })),
});

/** What the list's sections are drawn from, in the checks store. */
interface ListedFrom {
  rows: Row[];
  doors: DoorRow[];
  stones: Stone[];
  elsewhere: Elsewhere[];
}

/** Every section the list shows, for these checks, search, filters and
 * nearest answer. */
export function sectionsOf(
  { rows, doors, stones, elsewhere }: ListedFrom,
  query: string,
  filter: Filter,
  known: KnownFilter,
  nearby: Nearby | null,
): Section[] {
  const shown = areas(rows, query, filter, known);
  return [
    ...doorSections(doors),
    ...stoneSection(stones, filter, query),
    ...elsewhereSection(elsewhere, filter, query),
    ...(nearby ? byNearest(shown, nearby.checks) : shown).map(areaSection),
  ];
}

/** The sections the list shows right now, for a handler: reads the stores
 * when it's called, so what only a click needs isn't subscribed to. */
export const sectionsNow = () =>
  sectionsOf(
    useChecks.getState(),
    useUi.getPath("checks.query"),
    useUi.getPath("checks.filter"),
    useUi.getPath("checks.known"),
    useNearby.getState().nearby,
  );
