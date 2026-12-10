import type { ReactNode } from "react";
import { VirtuosoMockContext } from "react-virtuoso";

/** A viewport tall enough for every row a test shows: jsdom lays nothing
 * out, so a virtual list would otherwise draw none. */
const ALL = { viewportHeight: 100_000, itemHeight: 34 };

/** `render`'s options for a page with a virtual list: every row drawn. */
export const virtual = {
  wrapper: ({ children }: { children: ReactNode }) => (
    <VirtuosoMockContext.Provider value={ALL}>
      {children}
    </VirtuosoMockContext.Provider>
  ),
};
