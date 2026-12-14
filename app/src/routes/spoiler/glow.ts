import { createContext, use } from "react";
import type { Need } from "@/lib/spoiler/rows";

/** How a card relates to the picked one: it gives something the pick
 * needs, or one option of several, or the pick opens it up. */
export type Glow = Need | "unlocked";

/** How each card relates to the picked one, by key. */
export const GlowContext = createContext<Map<string, Glow>>(new Map());

/** How the card with `key` relates to the pick, if it does. */
export function useGlow(key?: string): Glow | undefined {
  const glows = use(GlowContext);

  return key === undefined ? undefined : glows.get(key);
}
