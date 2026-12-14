import { createContext } from "react";

/** The colors the picker last committed. */
export const RecentsContext = createContext<readonly string[]>([]);

/** Commits a color to the recents. Never changes, so what only commits
 * doesn't draw when the list does. */
export const SetRecentsContext = createContext<
  (
    next: readonly string[] | ((prev: readonly string[]) => readonly string[]),
  ) => void
>(() => {});
