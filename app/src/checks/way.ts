import type { NeedStep } from "@/bindings";

/** `a`, `a and b`, `a, b and c`. */
export function listed(words: string[]) {
  if (words.length < 2) return words.join("");
  return `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}

/** Where a step leads, in words. */
export function placeOf({ from, to }: NeedStep) {
  if (!to) return "The check";
  if (!from) return `Warp → ${to}`;
  return from === to ? to : `${from} → ${to}`;
}
