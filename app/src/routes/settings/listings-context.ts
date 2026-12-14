import { createContext } from "react";
import type { Listed, Overlap } from "@/lib/mods";

/** What the mod cards know of the mods' folders: each mod's listing by
 * path, and for each mod in order what it shares with those above it. */
export interface Listings {
  listed: Record<string, Listed | undefined>;
  shared: (Overlap | null)[];
}

/** The listings around a mod card, read by each card for its own mod. */
export const ListingsContext = createContext<Listings>({
  listed: {},
  shared: [],
});
