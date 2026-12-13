import { createContext } from "react";
import type { PlandoOptions } from "@/bindings";

/** What the plando can pick from, as its read stands. */
export interface PlandoLoad {
  options: PlandoOptions | undefined;
  error: string | undefined;
  loading: boolean;
}

/** The plando's read of the game, shared by the table's parts and the
 * map, which each take what they draw from it. */
export const PlandoOptionsContext = createContext<PlandoLoad>({
  options: undefined,
  error: undefined,
  loading: false,
});
