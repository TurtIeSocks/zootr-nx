import type { Need } from "@/lib/spoiler/rows";

/** How a card or an arrow relates to the picked check: it gives something
 * the pick needs, or one option of several, or the pick opens it up. */
export type Glow = Need | "unlocked";

/** What each is called: to screen readers on the Spoiler Log's cards, and
 * on the Dev map's chains. */
export const GLOW_NOTES: Record<Glow, string> = {
  all: "needed",
  any: "one option",
  unlocked: "unlocked",
};

/** The colour each draws in, as a text colour for `currentColor`: gold for
 * what's needed and what's one option (dashed, where it's drawn as a
 * line), blue for what the pick unlocks. */
export const GLOW_INK: Record<Glow, string> = {
  all: "text-gold",
  any: "text-gold",
  unlocked: "text-info-ink",
};
