import type { MapState } from "@/bindings";
import { xz } from "@/lib/map/levels";

/** A check's or stone's pin, as {@link placeOf} places it. */
interface Placed {
  at: (number | null)[];
  grotto: string | null;
}

/** Where each check and stone in `state` stands on its map: one in a
 * grotto at its grotto's mouth, where `fanOut` rings it with the rest of
 * the grotto's, any other where it is. The map, the minimap and the plando
 * map all place pins through it. */
export function placeOf(state: MapState) {
  const mouths = new Map(state.grottos.map((g) => [g.id, xz(g)]));
  return (p: Placed): readonly [number, number] =>
    (p.grotto ? mouths.get(p.grotto) : undefined) ?? xz(p);
}
