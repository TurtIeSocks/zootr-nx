import { createContext, use } from "react";
import type { Glow } from "@/lib/spoiler/glow";

/** How each card relates to the picked one, by key. */
export const GlowContext = createContext<Map<string, Glow>>(new Map());

/** How the card with `key` relates to the pick, if it does. */
export function useGlow(key?: string): Glow | undefined {
  const glows = use(GlowContext);

  return key === undefined ? undefined : glows.get(key);
}
