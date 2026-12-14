import { createContext } from "react";
import type { StartInventory as Start } from "@/bindings";
import type { Loaded } from "@/lib/use-load";

/** What the grid's All and None are measured against: the setting's own
 * start, and the full arsenal over it, as loaded. */
export interface Arsenal {
  start: Start;
  armed: Loaded<Start>;
}

/** The arsenal around the starting inventory's parts. */
export const ArsenalContext = createContext<Arsenal>({
  start: {},
  armed: { status: "loading" },
});
