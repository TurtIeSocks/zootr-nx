import type { DoorRow, Elsewhere, HintSource, Nearby, Row } from "@/bindings";
import type { Foldable } from "@/lib/checks/folds";
import { saidText, unfoundFirst } from "@/lib/checks/hints";
import { byNearest, useNearby } from "@/lib/checks/nearby";
import {
  type Area,
  areas,
  type Counts,
  type Filter,
  type KnownFilter,
} from "@/lib/checks/rows";
import { KINDS } from "@/routes/checks/doors";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** One row of the list, of whichever kind. */
export type Item =
  | { kind: "check"; row: Row }
  | { kind: "door"; door: DoorRow }
  | { kind: "hint"; hint: HintSource }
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

/** What a filter keeps of the hints and Link's items elsewhere, by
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

/** The sections of hints, a kind each: its heading, and the key its fold is
 * kept by. */
const HINTS = [
  { kind: "stone", key: "stones", name: "Gossip stones" },
  { kind: "special", key: "special", name: "Special hints" },
] as const;

/** The hints the filter and search keep, a section per kind, by where each
 * is told, folded until opened. None of a kind the seed hasn't, or when
 * none are kept. */
const hintSections = (
  hints: HintSource[],
  filter: Filter,
  query: string,
): Section[] => {
  const keep = keepsDone(filter);
  return HINTS.flatMap(({ kind, key, name }) => {
    const of = hints.filter((h) => h.kind === kind);
    const kept = of
      .filter((h) => keep(h.read))
      .filter((h) =>
        matches(query, h.title, h.map, ...(h.says ?? []).map(saidText)),
      )
      .sort((a, b) => a.map.localeCompare(b.map));
    if (kept.length === 0) return [];
    return [
      {
        key,
        byDefault: true,
        area: false,
        name,
        done: of.filter((h) => h.read).length,
        total: of.length,
        items: kept.map((hint) => ({ kind: "hint", hint })),
      },
    ];
  });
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
  hints: HintSource[];
  elsewhere: Elsewhere[];
}

/** Every section the list shows, for these checks, search, filters and
 * nearest answer. */
export function sectionsOf(
  { rows, doors, hints, elsewhere }: ListedFrom,
  query: string,
  filter: Filter,
  known: KnownFilter,
  nearby: Nearby | null,
): Section[] {
  const shown = areas(rows, query, filter, known);
  return [
    ...doorSections(doors),
    ...hintSections(hints, filter, query),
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
