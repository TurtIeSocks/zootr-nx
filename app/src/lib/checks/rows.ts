import type {
  CheckStatus,
  ChecksEvent,
  RoomHint,
  Row,
  StatusOf,
} from "@/bindings";
import { same } from "@/lib/api";

/** An area's shown rows and its whole count. */
export interface Area {
  name: string;
  /** The rows shown, after the filter. */
  rows: Row[];
  done: number;
  total: number;
  /** How many of the whole area stand each way now. */
  counts: Counts;
}

/** What a check's text dialog edits. */
export type Edit = "Note" | "Name";

/** The user's label, else the check's name (`placeOf`). History fills the
 * names in for every seed; the ids only satisfy types. */
export const nameOf = (r: Row) => r.label || placeOf(r);
/** Its hand-written name, else the place, else what it held: the name
 * without the user's label. */
export const placeOf = (r: Row) =>
  r.spot.custom || r.spot.place || r.spot.chest_name || r.spot.vanilla;
/** The row's area by name. */
export const areaOf = (r: Row) => r.spot.area_name || r.spot.area;
/** Whether the check is in the Dream World, by its folder: a seed from
 * before the area had our name calls it another. */
export const inDreamWorld = (r: Row) => r.spot.area === "DreamWorld";

/** Whether the row counts toward the totals: a check on the player's
 * exclusion list holds filler only, and still ticks, but is left out. */
export const isCounted = (r: Row) => !r.spot.excluded;

/** Set aside by hand. The check still stands there to get. */
const isSkipped = (r: Row) => r.mark?.kind === "Skipped";

/** Checked, or set aside. */
export const isDone = (r: Row) => r.checked || isSkipped(r);

/** Orders names alphabetically. */
const byName = (a: string, b: string) => a.localeCompare(b);

/** A status without the items a Needs lists. */
export type StatusKind = "done" | "in_logic" | "needs" | "unknown";

/** What a row's look and count go by: its status's kind, or skipped, which
 * logic knows nothing of. */
export type LookKind = StatusKind | "skipped";

/** The status's kind. */
export const kindOf = (status: CheckStatus): StatusKind =>
  typeof status === "string" ? status : "needs";

/** A row's status as it stands: done once ticked, whatever logic last
 * said. */
const statusOf = (r: Row): CheckStatus => (r.checked ? "done" : r.status);

/** A row's look. A skip shows over what logic says, until it's ticked. */
export const lookOf = (r: Row): LookKind =>
  !r.checked && isSkipped(r) ? "skipped" : kindOf(statusOf(r));

/** The items a Needs status lists, each once per copy. None for any other. */
export const needsOf = (status: CheckStatus) =>
  typeof status === "string" ? [] : status.needs.items;

/** Each other status's name, none for unknown. */
const STATUS_LABELS: Record<
  Exclude<StatusKind, "needs">,
  string | undefined
> = {
  done: "Done",
  in_logic: "Available",
  unknown: undefined,
};

/** The status's name: "Available", "Needs 2", "Done", or none for
 * unknown. A Needs counts items and events not done yet together. One that
 * lists none is a check the bench's playthrough never reaches. */
function statusLabel(status: CheckStatus) {
  if (typeof status === "string") return STATUS_LABELS[status];
  const { length } = status.needs.items;
  return length === 0 ? "Never reached" : `Needs ${length}`;
}

/** The row's standing in words. A skipped one says so, then what logic
 * still says of it: "Skipped, Available". */
export const standingLabel = (r: Row) =>
  [lookOf(r) === "skipped" && "Skipped", statusLabel(statusOf(r))]
    .filter(Boolean)
    .join(", ") || undefined;

/** In logic now: Link can get it with what he holds. */
export const isInLogic = (r: Row) => r.status === "in_logic";

/** Link has it: the game ticked it, or it's marked got by hand. A skipped
 * check is done, but not had. */
export const isHad = (r: Row) => r.checked || r.mark?.kind === "Got";

/** Which rows show, in the picker's order: every one, those not done,
 * those Link has, those in logic, or those with a mark. */
export const FILTERS = [
  { id: "all", label: "All", keep: () => true },
  { id: "remaining", label: "Remaining", keep: (r: Row) => !isDone(r) },
  { id: "have", label: "Have", keep: isHad },
  { id: "logic", label: "Available", keep: isInLogic },
  { id: "marked", label: "Marked", keep: (r: Row) => r.mark !== null },
] as const;

/** A filter's id. */
export type Filter = (typeof FILTERS)[number]["id"];

/** The rows `filter` keeps. */
const keeps = (filter: Filter) =>
  FILTERS.find((f) => f.id === filter)?.keep ?? (() => true);

/** Link saw its item out in the world, and hasn't got it yet. */
export const isKnown = (r: Row) => r.known && !r.checked;

/** The item as far as Link knows: what he got, or what he saw lying
 * there, where an ice trap still passes for another. None until either. */
export function itemSeen(r: Row) {
  const item = r.spot.item_name || r.spot.item;
  if (r.checked) return item;
  return r.known ? r.spot.passes_for || item : null;
}

/** What the known filter does with the checks Link knows, in its picker's
 * order. It composes with the filter beside it. */
export const KNOWN_FILTERS = [
  { id: "all", label: "Show known", keep: () => true },
  { id: "only", label: "Only known", keep: isKnown },
  { id: "hide", label: "Hide known", keep: (r: Row) => !isKnown(r) },
] as const;

/** A known filter's id. */
export type KnownFilter = (typeof KNOWN_FILTERS)[number]["id"];

/** The rows both `filter` and `known` keep. */
export function keepsBoth(filter: Filter, known: KnownFilter) {
  const keep = keeps(filter);
  const knownKeep =
    KNOWN_FILTERS.find((f) => f.id === known)?.keep ?? (() => true);
  return (r: Row) => keep(r) && knownKeep(r);
}

/** How many checks wear each look, and how many are known, whatever their
 * look. One with none is left out. */
export type Counts = Partial<Record<LookKind | "known", number>>;

/** How `rows` stand. */
export function tally(rows: Row[]): Counts {
  const out: Counts = {};
  const add = (k: keyof Counts) => {
    out[k] = (out[k] ?? 0) + 1;
  };
  for (const r of rows) {
    add(lookOf(r));
    if (isKnown(r)) add("known");
  }
  return out;
}

/** Rows by area, both sorted by name. Counts cover the whole area, the
 * search and `filter` only change what's shown. */
export function areas(
  rows: Row[],
  query: string,
  filter: Filter,
  known: KnownFilter = "all",
): Area[] {
  const q = query.toLowerCase();
  const keep = keepsBoth(filter, known);
  const groups = new Map<string, Row[]>();
  for (const r of rows) {
    const k = areaOf(r);
    const group = groups.get(k);
    if (group) group.push(r);
    else groups.set(k, [r]);
  }
  return [...groups]
    .sort(([a], [b]) => byName(a, b))
    .map(([name, all]) => ({
      name,
      done: all.filter((r) => isCounted(r) && isDone(r)).length,
      total: all.filter(isCounted).length,
      counts: tally(all.filter(isCounted)),
      rows: all
        .filter(keep)
        .filter((r) =>
          [name, nameOf(r)].some((f) => f.toLowerCase().includes(q)),
        )
        .sort((a, b) => byName(nameOf(a), nameOf(b))),
    }))
    .filter((a) => a.rows.length > 0);
}

/** `rows` with one spot's row changed. */
export const update = (rows: Row[], hash: string, patch: Partial<Row>) =>
  rows.map((r) => (r.spot.hash === hash ? { ...r, ...patch } : r));

/** `rows` with each status in `statuses` taken. A row whose status reads
 * the same stays the same row, so it doesn't redraw. */
export function restand(rows: Row[], statuses: StatusOf[]) {
  const by = new Map(statuses.map((s) => [s.hash, s.status]));
  return rows.map((r) => {
    const status = by.get(r.spot.hash);
    return status === undefined || same(status, r.status)
      ? r
      : { ...r, status };
  });
}

/** `rows` with the check an event names ticked or unticked. A checked row
 * drops its hint, and says who checked it when the game didn't. */
export const flip = (
  rows: Row[],
  { hash, checked, by, ticked }: Omit<ChecksEvent, "seed">,
) =>
  update(rows, hash, {
    checked,
    by,
    // A spot the game takes over keeps the time it ticked.
    ...((ticked !== null || !checked) && { ticked }),
    ...(checked && { hint: null }),
  });

/** `rows` with the spots in `hashes` known and no others: an older save
 * loaded knows fewer. A row that doesn't change stays the same row, so it
 * doesn't redraw. */
export function markKnown(rows: Row[], hashes: string[]) {
  const set = new Set(hashes);
  return rows.map((r) => {
    const known = set.has(r.spot.hash);
    return known === r.known ? r : { ...r, known };
  });
}

/** `rows` with the room's hints, the whole list: each row not done takes
 * its hint, or drops one it had. */
export function rehint(rows: Row[], hints: RoomHint[]) {
  const by = new Map(hints.map((h) => [h.hash, h]));
  return rows.map((r) => {
    const hint = r.checked ? null : (by.get(r.spot.hash) ?? null);
    return hint === r.hint ? r : { ...r, hint };
  });
}

/** What a room hint says: the item and who it's for. */
export const hintText = ({ item, player }: RoomHint) =>
  `Hinted: ${item} for ${player}`;
