import type { Area } from "@/bindings";

/** The arrivals of `places` (`MAP/SPOT`) in `area`'s maps: its map at
 * `age` first, then the other age's, each followed by its alternative
 * map's. Each map's keep the order `places` gives them. */
export function arrivalsIn(places: string[], area: Area, age: 0 | 1): string[] {
  const order = [area.maps[age], area.maps[age === 0 ? 1 : 0]]
    .filter((m): m is string => m !== null)
    .flatMap((m) => [m, `${m}_Alternative`]);
  const maps = [...new Set(order)];
  return maps.flatMap((m) =>
    places.filter((p) => p.slice(0, p.indexOf("/")) === m),
  );
}

/** An arrival's spot, the part after its map. */
export const spotOf = (place: string) => place.slice(place.indexOf("/") + 1);
