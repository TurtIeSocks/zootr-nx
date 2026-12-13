import type { Row } from "@/bindings";
import type { DevView } from "@/features/map-view/dev-view";
import { areaOf, nameOf } from "@/lib/checks/rows";

/** The text one of a check's fields reads, for a tag to search. */
type Field = (r: Row, dev: DevView) => (string | null | undefined)[];

const name: Field = (r) => [nameOf(r)];
const holds: Field = (r) => [r.spot.item_name, r.spot.item];

/** Dev mode's tags, `tag:value`, each the fields it searches. */
const TAGS: Record<string, Field> = {
  name,
  needs: (r) => [r.spot.need_words, r.spot.need],
  holds,
  has: holds,
  have: holds,
  was: (r) => [r.spot.chest_name, r.spot.vanilla],
  kind: (r) => [r.spot.kind],
  rule: (r, dev) => [dev.logic?.rules[r.spot.hash]],
  area: (r) => [areaOf(r), r.spot.area],
  hash: (r) => [r.spot.hash],
};

/** One part of a query: a value its field holds, or with `out` doesn't. */
interface Term {
  field: Field;
  value: string;
  out: boolean;
}

/** `-` to leave out, a tag, and a word or a quoted phrase. */
const TOKEN = /(-?)(?:([a-z]+):)?("[^"]*"?|\S*)/gi;

/** `query`'s terms. Tags count only in dev mode: out of it they're plain
 * words for the name, so nothing searches what a check holds. */
function terms(query: string, dev: DevView): Term[] {
  return [...query.matchAll(TOKEN)].flatMap(
    ([whole, minus = "", tag, raw = ""]) => {
      const field = tag && dev.on ? TAGS[tag.toLowerCase()] : undefined;
      // Without its tag, a word is the whole token: `nope:x` is a word.
      const text = field ? raw : whole.slice(minus.length);
      const value = text.replaceAll('"', "").toLowerCase();
      // A tag or a `-` still waiting for its value keeps everything.
      return value ? [{ field: field ?? name, value, out: !!minus }] : [];
    },
  );
}

/** Whether a check matches `query`: every word in its name, every
 * `tag:value` in its field, a `-` before either leaving out those that
 * match. A quoted value is searched as one phrase. */
export function matcher(query: string, dev: DevView) {
  const all = terms(query, dev);
  return (r: Row) =>
    all.every(
      ({ field, value, out }) =>
        out !==
        field(r, dev).some((text) => text?.toLowerCase().includes(value)),
    );
}

/** The tags {@link matcher} knows in dev mode. */
export const TAG_NAMES = Object.keys(TAGS);
