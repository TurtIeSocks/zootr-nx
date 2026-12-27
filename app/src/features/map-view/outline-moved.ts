import type { DevMoved, DevSorted } from "@/bindings";
import { count } from "@/lib/format";

/** What moved one way, by kind: "2 checks and 1 exit". */
function things({ checks, switches, exits }: DevMoved) {
  const all = [
    checks > 0 && count(checks, "check"),
    switches > 0 && (switches === 1 ? "1 switch" : `${switches} switches`),
    exits > 0 && count(exits, "exit"),
  ].filter((s) => s !== false);
  return [all.slice(0, -1).join(", "), all.at(-1)]
    .filter(Boolean)
    .join(" and ");
}

/** What an outline's save moved: "2 checks went back to the area", empty
 * where nothing did. `floor` is the dungeon's shown, none off a dungeon,
 * and `zones` how many were saved. */
export function movedSaid(
  { joined, left }: Pick<DevSorted, "joined" | "left">,
  floor: string | null,
  zones = 1,
) {
  const [into, out] = [things(joined), things(left)];
  const said = [
    out && `${out} went back to the ${floor === null ? "area" : "room"}`,
    into && `${into} joined ${zones > 1 ? "a" : "the"} zone`,
  ].filter(Boolean);
  return said.join(", ");
}
