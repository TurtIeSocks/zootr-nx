import { count } from "@/lib/format";

/** "differs in N changes", or nothing at none. A change is a setting or a
 * pane entry: a pin, a palette, a pool or a track. */
export function DiffersIn({ n }: { n: number }) {
  return n > 0 && <span>· differs in {count(n, "change")}</span>;
}
