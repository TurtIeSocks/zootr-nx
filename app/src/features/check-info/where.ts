import type { Held, Spot } from "@/bindings";
import { type Part, parts } from "@/lib/spoiler/rows";

/** Each item `ids` names, once, as a link to where it is. */
export function where(ids: string[], spots: Spot[], start: Held[]): Part[] {
  return [...new Set(ids)]
    .flatMap((id) => parts(id, [id], spots, start, true))
    .filter((p) => !("text" in p) && p.giver)
    .flatMap((p, i) => (i === 0 ? [p] : [{ text: " · " }, p]));
}
