import { createContext, use } from "react";

/** Where each pin stands once the overlapping ones are spread, by hash. */
export type Spread = Map<string, readonly [number, number]>;

/** The spread of the level's pins, from the nearest {@link SpreadScope}. */
export const SpreadContext = createContext<Spread>(new Map());

/** The nearest {@link SpreadScope}'s spread. */
export const useSpread = () => use(SpreadContext);
