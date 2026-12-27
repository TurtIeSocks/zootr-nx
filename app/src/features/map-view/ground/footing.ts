import type { Hit } from "./stage";

/** How far from a click on a steep face the ground is looked for, and how
 * much higher or lower, in m. */
export const AROUND = 3;
const LEVEL = 1;

/** The ground nearest `hit` that's no steeper than `most`, about as high as
 * it: `seen` is the ground round it, by pixel, x, y, z and how steep. None
 * where there's none near. */
export function standBy(
  seen: Float32Array,
  { at: [x, y, z] }: Hit,
  most: number,
): Hit | null {
  let best: Hit | null = null;
  let least = AROUND;
  for (let i = 0; i < seen.length; i += 4) {
    const [a = 0, b = 0, c = 0, slope = 0] = seen.subarray(i, i + 4);
    // Where nothing was drawn, all four are 0.
    if (!(a || b || c) || slope > most || Math.abs(b - y) > LEVEL) continue;
    const off = Math.hypot(a - x, b - y, c - z);
    if (off <= least) [least, best] = [off, { at: [a, b, c], slope }];
  }
  return best;
}
