import type { Spot } from "@/bindings";
import { search } from "@/lib/spoiler/rows";

/** The last search's spots, query and answer. */
let last: { spots: Spot[]; query: string; found: Spot[] } | undefined;

/** The spots `query` leaves, as {@link search} answers. The count and the
 * table each subscribe to the query for themselves, so each asks for the
 * same search on one change: the second asking gets the first's array. */
export function foundChecks(spots: Spot[], query: string) {
  if (last?.spots === spots && last.query === query) return last.found;
  last = { spots, query, found: search(spots, query) };
  return last.found;
}
