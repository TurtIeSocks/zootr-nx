import { createContext, use } from "react";

/** What the rows need to tell what's new since you last looked. */
export interface Seen {
  /** Whether the log being written differs from the one looked at: then
   * every row is new. */
  other: boolean;
  /** The next id as the page opened: rows from it on are new. */
  from: number;
}

/** Where the page's {@link Seen} comes from, for the rows to read. */
export const SeenContext = createContext<Seen>({ other: false, from: 0 });

/** Whether row `id` is new since you last looked. */
export function useFresh(id: number) {
  const { other, from } = use(SeenContext);

  return other || id >= from;
}
