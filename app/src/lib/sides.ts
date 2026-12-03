import type { Side, WarpSpot } from "@/bindings";

/** A spot by a thing a warp lands at: its label, and what it does. */
export interface SpotOption {
  id: WarpSpot;
  label: string;
  line: string;
}

/** The spot a warp picks itself, and the one that leads until a pick. */
export const AUTO: SpotOption = {
  id: "auto",
  label: "Auto",
  line: "Where Link can use it, else the first spot in bounds",
};

/** Every spot a warp lands at, `Auto` first: the one copy of their labels
 * and lines. */
export const SPOTS: SpotOption[] = [
  AUTO,
  {
    id: "front",
    label: "Front",
    line: "In front of it, the side it opens from",
  },
  { id: "back", label: "Back", line: "Behind it" },
  { id: "left", label: "Left", line: "On its left" },
  { id: "right", label: "Right", line: "On its right" },
  { id: "top", label: "Top", line: "On its top face" },
  { id: "below", label: "Below", line: "On the floor under it" },
];

const FOUR: readonly WarpSpot[] = ["front", "back", "left", "right"];

/** The four sides round an actor, for a picker of a side alone. */
export const SIDES = SPOTS.filter((s) => FOUR.includes(s.id)).map(
  ({ id, label }) => ({ id: id as Side, label }),
);
