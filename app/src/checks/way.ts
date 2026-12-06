import type { NeedStep, StepRead } from "@/bindings";

/** `a`, `a and b`, `a, b and c`, or with `or` at the end. */
export function listed(words: string[], last = "and") {
  if (words.length < 2) return words.join("");
  return `${words.slice(0, -1).join(", ")} ${last} ${words.at(-1)}`;
}

/** Where a step leads, in words. */
export function placeOf({ from, to }: NeedStep) {
  if (!to) return "The check";
  if (!from) return `Warp → ${to}`;
  return from === to ? to : `${from} → ${to}`;
}

/** A step at one age in words: what Link holds that meets it, or what he
 * still lacks, one of them or all. */
export function readOf({ met, parts, any }: StepRead) {
  if (met) return `has ${parts.length ? listed(parts) : "it"}`;
  if (any && parts.length > 1) return `one of: ${listed(parts, "or")}`;
  return parts.join(" + ");
}
