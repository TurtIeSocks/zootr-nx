import { createContext } from "react";

/** The colors the picker last committed, and how to commit one. */
export interface RecentsValue {
  recents: readonly string[];
  setRecents: (
    next: readonly string[] | ((prev: readonly string[]) => readonly string[]),
  ) => void;
}

/** The recents of the {@link Recents} around a picker. */
export const RecentsContext = createContext<RecentsValue>({
  recents: [],
  setRecents: () => {},
});
