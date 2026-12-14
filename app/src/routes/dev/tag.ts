/** A placement of an actor: its actor's name and its own `Name`, if any. */
interface Placed {
  actor: string;
  label: string | null;
}

/** A placement the search reads: also the check it is if it has a name,
 * and its hash as text. */
interface Found extends Placed {
  check: string | null;
  hash: string;
}

/** What tells `placed` from its actor's other placements in `list`: its own
 * name, else its place among them. None when the actor is placed once. */
export function tag<T extends Placed>(list: T[], placed: T): string | null {
  const same = list.filter((p) => p.actor === placed.actor);
  if (same.length === 1) return null;
  return placed.label ?? `#${same.indexOf(placed) + 1}`;
}

/** A hash as the CLI and logs print it: sixteen hex digits. */
export const hex = (hash: string) =>
  BigInt(hash).toString(16).padStart(16, "0");

/** A query that reads as a hex hash, `0x` or `#` dropped, else null. */
const hexQuery = (q: string) => {
  const digits = q.replace(/^(0x|#)/, "");
  return /^[0-9a-f]+$/.test(digits) ? digits : null;
};

/** Whether `placed`'s actor, own name, check name or hash holds `query`,
 * any case. The hash matches in decimal, or in hex with or without `0x`
 * or `#` and its leading zeros. */
export function matches(placed: Found, query: string): boolean {
  const q = query.toLowerCase().trim();
  const h = hexQuery(q);
  return (
    [placed.actor, placed.label ?? "", placed.check ?? "", placed.hash].some(
      (t) => t.toLowerCase().includes(q),
    ) ||
    (h !== null && /^\d+$/.test(placed.hash) && hex(placed.hash).includes(h))
  );
}
