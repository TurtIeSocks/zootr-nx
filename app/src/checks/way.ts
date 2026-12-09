import type { NeedStep } from "@/bindings";

/** `a`, `a and b`, `a, b and c`. */
export function listed(words: string[]) {
  if (words.length < 2) return words.join("");
  return `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}

/** Where a step leads, in words: its area for the area's door. */
export function placeOf({ from, to, reach }: NeedStep) {
  if (!to) return "The check";
  if (reach) return to;
  if (!from) return `Warp → ${to}`;
  return from === to ? to : `${from} → ${to}`;
}
