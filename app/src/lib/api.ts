type Result<T> = { status: "ok"; data: T } | { status: "error"; error: string };
/** What a backend command failed with. The backend has already written it
 * to the app log, so the toasts don't write it again. */
export class CommandError extends Error {
  name = "CommandError";
}

/** A command's data, or its error as a `CommandError` thrown. */
export async function call<T>(result: Promise<Result<T>>): Promise<T> {
  const r = await result;
  if (r.status === "error") throw new CommandError(r.error);
  return r.data;
}

/** Whether two values hold the same data. */
export const same = (a: unknown, b: unknown) =>
  JSON.stringify(a) === JSON.stringify(b);

/** Whether two records hold the same entries, whatever order their keys
 * came in, each pair of values compared by `eq` (`===` unless given). */
export const sameEntries = <T>(
  a: Record<string, T>,
  b: Record<string, T>,
  eq: (x: T | undefined, y: T | undefined) => boolean = (x, y) => x === y,
) => {
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length && keys.every((k) => eq(a[k], b[k]))
  );
};

/** An updater that keeps the old value when `next` holds the same data, so
 * nothing reading it redraws and forms holding it keep their edits. */
export const keep =
  <T>(next: T) =>
  (prev: T): T =>
    same(prev, next) ? prev : next;

/** What an error says, whatever was thrown. */
export function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** An error's two parts: what a player reads, and the details under it
 * (after a blank line), which only some errors carry. */
export function errorParts(error: string): { said: string; details?: string } {
  const at = error.indexOf("\n\n");
  if (at < 0) return { said: error };
  return { said: error.slice(0, at), details: error.slice(at + 2) };
}
