import { createContext, use } from "react";

/** What the page had looked at when it opened, and the log it's on now. */
export interface Seen {
  /** The log being written now. */
  now: string | null;
  /** The log and next id as the page opened. */
  last: { log: string | null; id: number };
}

/** Where the page's {@link Seen} comes from, for the rows to read. */
export const SeenContext = createContext<Seen>({
  now: null,
  last: { log: null, id: 0 },
});

/** Whether row `id` is new since you last looked. */
export function useFresh(id: number) {
  const { now, last } = use(SeenContext);
  return now !== last.log || id >= last.id;
}
