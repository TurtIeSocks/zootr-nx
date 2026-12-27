import { createContext, use } from "react";
import { type Point, xyz } from "@/lib/map/levels";

/** Where each pin stands once the overlapping ones are spread, by hash. */
export type Spread = Map<string, readonly [number, number]>;

/** The spread of the level's pins, from the nearest {@link SpreadScope}. */
export const SpreadContext = createContext<Spread>(new Map());

/** The nearest {@link SpreadScope}'s spread: none in 3D, where each mark
 * stands at its true spot. */
export const useSpread = () => use(SpreadContext);

/** Where `p` stands in `spread`, by `hash`, else at its own spot. */
export function placeIn(
  spread: Spread,
  hash: string,
  p: { at: (number | null)[] },
): Point {
  const [x, y, z] = xyz(p);
  const [sx, sz] = spread.get(hash) ?? [x, z];
  return [sx, y, sz];
}

/** Where `p` stands, by `hash`: off any mark it would cover. */
export const usePlace = (hash: string, p: { at: (number | null)[] }) =>
  placeIn(useSpread(), hash, p);
