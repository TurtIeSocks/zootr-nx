import type { Row } from "@/bindings";

/** How a check's pin stands at a step of the bench's playthrough. */
type Look = "done" | "next" | "locked" | "never";

/** The rounds that hold a check on the Way of the Hero, in order. */
export const heroRounds = (rows: Row[]): number[] => {
  const rounds = new Set<number>();
  for (const r of rows) {
    if (r.spot.hero && r.spot.round != null) rounds.add(r.spot.round);
  }
  return [...rounds].sort((a, b) => a - b);
};

/** How many steps the slider has: one per round, or with `hero` one per
 * round that holds a hero check. */
export const lastStep = (rows: Row[], rounds: number, hero: boolean) =>
  hero ? heroRounds(rows).length : rounds;

/** The round a step has collected up to (0 at the start), and the round it
 * lights next, if one is left. With `hero`, each step is the next round
 * that holds a hero check, and the one after it is the next to light. */
export function reach(
  rows: Row[],
  step: number,
  hero: boolean,
): { done: number; next: number | null } {
  if (!hero) return { done: step, next: step + 1 };
  const rounds = heroRounds(rows);
  const at = Math.min(step, rounds.length);
  return { done: rounds[at - 1] ?? 0, next: rounds[at] ?? null };
}

/** How `row` stands with rounds up to `done` collected and `next` lit. A
 * check no round holds (its item isn't one a rule names) stands as the
 * bench left it: it has no sphere to step through. */
function lookOf(row: Row, done: number, next: number | null): Look | null {
  if (row.status === "unknown") return "never";
  const round = row.spot.round;
  if (round == null) return null;
  if (round <= done) return "done";
  return round === next ? "next" : "locked";
}

/** Each row's looks, once made, so a row that looks as it did at the last
 * step is the same row and its pin doesn't redraw. */
const made = new WeakMap<Row, Partial<Record<Look, Row>>>();

/** `row` as it looks at `look`: collected, lit, locked, or never reached,
 * which shows as a check that needs nothing there is to find. */
function shown(row: Row, look: Look): Row {
  const kept = made.get(row) ?? {};
  made.set(row, kept);
  const had = kept[look];
  if (had) return had;
  const looks = {
    done: { ...row, checked: true },
    next: { ...row, status: "in_logic" as const },
    locked: { ...row, status: "unknown" as const },
    never: { ...row, status: { needs: { items: [] } } },
  };
  kept[look] = looks[look];
  return looks[look];
}

/** The bench's rows as they stand at `step`: collected in rounds up to it,
 * the next round lit, later ones locked, and a check the playthrough never
 * reaches told apart from them. */
export function stepRows(rows: Row[], step: number, hero: boolean): Row[] {
  const { done, next } = reach(rows, step, hero);
  return rows.map((row) => {
    const look = lookOf(row, done, next);
    return look ? shown(row, look) : row;
  });
}
