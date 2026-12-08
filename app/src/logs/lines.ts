import type { Level, Line } from "@/bindings";

/** Lines kept on screen. The app's log file keeps everything. */
export const CAP = 2000;

/** The app log store: its lines, and where they're written. */
export interface AppLog {
  /** The newest {@link CAP} lines, oldest first, each with its `seq` as
   * its id for the selection. */
  lines: (Line & { id: number })[];
  /** One past the newest line's number. */
  next: number;
  /** This run's file. */
  file: string | null;
  /** Why there's no file. */
  unsaved: string | null;
  /** Why picking the log back up failed. */
  error?: string;
}

/** The store before the backend says anything. */
export const EMPTY: AppLog = { lines: [], next: 0, file: null, unsaved: null };

/** `log` with `lines` added in `seq` order, skipping any it already holds.
 * Threads in the backend can send lines out of order, so a late one slots
 * in where it belongs rather than being dropped. */
export function add(log: AppLog, lines: Line[]): AppLog {
  const held = new Set(log.lines.map((l) => l.id));
  const fresh = lines.filter((l) => !held.has(l.seq));
  if (fresh.length === 0) return log;
  const all = [...log.lines, ...fresh.map((l) => ({ ...l, id: l.seq }))];
  all.sort((a, b) => a.id - b.id);
  return {
    ...log,
    lines: all.slice(-CAP),
    next: Math.max(log.next, ...fresh.map((l) => l.seq + 1)),
  };
}

/** Every level, worst first. */
export const LEVELS: Level[] = ["error", "warn", "info", "debug"];

/** The lines left after the filter and the hidden levels. Debug lines
 * show only with developer tools on. */
export function visible<T extends Line>(
  lines: T[],
  grep: string,
  hidden: Level[],
  devTools: boolean,
): T[] {
  const needle = grep.trim().toLowerCase();
  return lines.filter(
    (l) =>
      !hidden.includes(l.level) &&
      (devTools || l.level !== "debug") &&
      (needle === "" || l.text.toLowerCase().includes(needle)),
  );
}

/** One line as the file writes it. */
export const lineOf = (l: Line) => `${l.time}  ${l.level.padEnd(5)}  ${l.text}`;

/** Lines as text to paste, one each. */
export const textOf = (lines: Line[]) => lines.map(lineOf).join("\n");

/** Seconds into the day of a line's `HH:MM:SS`. */
const secondsOf = (time: string) => {
  const [h = 0, m = 0, s = 0] = time.split(":").map(Number);
  return h * 3600 + m * 60 + s;
};

/** The error line a toast of `said` at `at` wrote or came with: among the
 * error lines that say it (the backend swaps home for `~`, so either may
 * hold the other), the nearest in time of day, else the newest error line
 * within a minute. */
export function lineFor<T extends Line>(
  lines: T[],
  said: string,
  at: number,
): T | undefined {
  const d = new Date(at);
  const now = d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds();
  const apart = (l: Line) => {
    const gap = Math.abs(secondsOf(l.time) - now);
    return Math.min(gap, 86400 - gap);
  };
  const errors = lines.filter((l) => l.level === "error");
  const first = said.split("\n")[0] ?? said;
  const same = errors.filter(
    (l) => l.text.includes(first) || first.includes(l.text),
  );
  const best = (from: T[]) =>
    from.reduce<T | undefined>(
      (b, l) => (!b || apart(l) <= apart(b) ? l : b),
      undefined,
    );
  const found = best(same);
  if (found) return found;
  return best(errors.filter((l) => apart(l) <= 60));
}
