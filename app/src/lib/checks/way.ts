import type { NeedStep } from "@/bindings";

/** `a`, `a and b`, `a, b and c`. */
export function listed(words: string[]) {
  if (words.length < 2) return words.join("");
  return `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}

/** Where a step leads, in words: its area for the area's door. A step on
 * the way to setting a flag names the flag. */
export function placeOf({ from, to, reach, flag }: NeedStep) {
  if (!to) return "The check";
  if (reach) return to;
  if (flag && !from) return `${flag}, set at ${to}`;
  const where = !from ? `Warp → ${to}` : from === to ? to : `${from} → ${to}`;
  return flag ? `${where} (for ${flag})` : where;
}
