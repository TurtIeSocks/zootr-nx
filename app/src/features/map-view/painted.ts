import { useMemo } from "react";
import type { MapState } from "@/bindings";
import {
  type Drawn,
  loadPicture,
  readDrawn,
} from "@/features/map-view/picture";
import {
  type Box,
  grown,
  holding,
  type Level,
  spanOf,
  spotsOn,
} from "@/lib/map/levels";
import { useLoad } from "@/lib/use-load";

/** The room left round what fills the view, against its span: the biggest
 * mark on its edge, a dungeon's door on the minimap, shows whole. */
export const EDGE = 0.03;

/** The part of a picture `drawn` draws on, each side as a share of the
 * picture's own. None where it's blank. */
export function partOf({ wide, tall, at }: Drawn): Box | null {
  let [left, top, right, bottom] = [wide, tall, -1, -1];
  for (let y = 0; y < tall; y++)
    for (let x = 0; x < wide; x++) {
      if (!at(x, y)) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = y;
    }
  if (right < 0) return null;
  return [
    left / wide,
    top / tall,
    (right + 1 - left) / wide,
    (bottom + 1 - top) / tall,
  ];
}

/** Points on a map, x and z in m. */
type Spots = ReturnType<typeof spotsOn>;

/** `part` of the frame `whole` and the points `spots`, with room round them.
 * Only a mark on the picture's edge takes it past `whole`. */
export function filled(whole: Box, [u, v, w, d]: Box, spots: Spots): Box {
  const [left, top, wide, deep] = whole;
  const part: Box = [left + u * wide, top + v * deep, w * wide, d * deep];
  const by = spanOf(holding(part, spots, 0), whole) * EDGE;
  const [x, z, bw, bd] = grown(part, by);
  const [l, t] = [Math.max(x, left), Math.max(z, top)];
  const painted: Box = [
    l,
    t,
    Math.min(x + bw, left + wide) - l,
    Math.min(z + bd, top + deep) - t,
  ];
  return holding(painted, spots, by);
}

/** The painted part of each map read so far, by its pictures' names. */
const read = new Map<string, Box | null>();

/** Reads the map of `pictures`, their names joined, into {@link read}. One
 * whose pictures don't load is left out, to be tried again. */
async function readPart(pictures: string) {
  if (!pictures || read.has(pictures)) return;
  const got = await Promise.all(
    pictures.split(",").map((name) => loadPicture(name).catch(() => null)),
  );
  const images = got.flatMap((img) => img ?? []);
  if (images.length > 0) read.set(pictures, partOf(readDrawn(images)));
}

/** The part of the frame `whole` that `pictures` (their names, joined)
 * paint and `level` stands its marks on: all of it until they're read, or
 * with none. */
export function usePainted(
  whole: Box,
  pictures: string,
  state: MapState,
  level: Level,
): Box {
  // Its answer is in `read`, which has a map seen before on its first draw.
  useLoad(readPart, pictures);

  const part = read.get(pictures);

  // Kept: the map's callbacks compare it.
  return useMemo(
    () => (part ? filled(whole, part, spotsOn(state, level)) : whole),
    [whole, part, state, level],
  );
}
