import type { GroundFloor, MapFloor } from "@/bindings";
import type { Hit } from "./stage";

/** How far a floor may lie from the ground pointed at and still be it, in
 * m: the picture's pixels are coarser than the floors. */
const SAME = 0.5;

/** Less water than this is a film, in m. */
const FILM = 0.05;

const m = (y: number | null) => `${(y ?? 0).toFixed(1)} m`;

/** What the map says of the ground at `hit`: how high and steep it is, and
 * the `floors` at that spot under it, highest first. `floats` is how deep
 * Link, a `child` or not, floats, and `at` the dungeon floor it's on. */
export function tipLines(
  hit: Hit,
  floors: MapFloor[],
  child: boolean,
  floats: number,
  at: GroundFloor | null,
): string[] {
  const y = hit.at[1];
  const off = (f: MapFloor) => Math.abs((f.y ?? 0) - y);
  const [on] = floors
    .filter((f) => off(f) < SAME)
    .sort((a, b) => off(a) - off(b));
  const wet = (f: MapFloor | undefined) => {
    const deep = f?.water ?? 0;
    if (deep < FILM) return "";
    const does = deep < floats ? "wades" : "swims";
    return `, ${m(deep)} of water (${child ? "child" : "adult"} ${does})`;
  };
  const slope = Math.round(on?.slope ?? hit.slope);
  return [
    `${m(on?.y ?? y)} high, ${slope}° slope${wet(on)}`,
    ...floors
      .filter((f) => f !== on && (f.y ?? 0) < y - SAME)
      .map((f) => `Under it: ${m(f.y)}${wet(f)}`),
    ...(at?.still ? [`${at.label} is drawn as placed in every state`] : []),
  ];
}
