import { createContext } from "react";
import type { Listed } from "@/lib/exclude";

/** What the locations pane lists, as the game's read stands. */
export interface LocationChecks {
  /** The checks the draft's settings deal. */
  checks: Listed[];
  /** Why the read failed, when it did. */
  error: string | undefined;
  /** The game is still being read. */
  reading: boolean;
}

/** The checks the pane's parts take what they draw from. */
export const LocationsContext = createContext<LocationChecks>({
  checks: [],
  error: undefined,
  reading: false,
});

/** The checks the filter shows, in both columns. */
export const ShownContext = createContext<Listed[]>([]);

/** No area is open: what the open areas read before one is. */
export const NONE_OPEN: ReadonlySet<string> = new Set();
