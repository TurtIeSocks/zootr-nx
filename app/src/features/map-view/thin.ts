/** A ring of `[x, z]` points in m, closed from its last to its first. */
type Ring = (number | null)[][];

/** How far a drawn outline may stray from the true one at pin radius `r`,
 * in m: under a pixel on a map 1200 wide. A power of two, so a zoom thins
 * the outlines again only each time it doubles. */
export const strayAt = (r: number) => 2 ** Math.floor(Math.log2(r * 0.09));

/** Pin radius `r` to the nearest quarter of a doubling, for what a zoom
 * needn't resize at every step: WebKit builds an outline's stroke again
 * for each new width, and a tenth of a pixel doesn't show. */
export const stepped = (r: number) => 2 ** (Math.round(Math.log2(r) * 4) / 4);

/** `rings` with only the points that show: none closer than `stray` to the
 * line drawn without it, and no ring smaller than that. A shape that small
 * all over stays whole. */
export function thin(rings: Ring[], stray: number): Ring[] {
  const shown = rings
    .filter((ring) => !within(ring, stray))
    .map((ring) => simplify(ring, stray))
    .filter((ring) => ring.length > 2);
  return shown.length > 0 ? shown : rings;
}

const x = (p: Ring[number] | undefined) => p?.[0] ?? 0;
const z = (p: Ring[number] | undefined) => p?.[1] ?? 0;

/** Whether `ring` is smaller than `size` both ways. */
function within(ring: Ring, size: number) {
  return [x, z].every((of) => {
    let [low, high] = [of(ring[0]), of(ring[0])];
    for (const p of ring) {
      low = Math.min(low, of(p));
      high = Math.max(high, of(p));
    }
    return high - low < size;
  });
}

/** `ring` by Douglas-Peucker, split at its first point and the one
 * farthest from it. */
function simplify(ring: Ring, stray: number): Ring {
  const n = ring.length;
  if (n < 4) return ring;
  const away = (p: Ring[number] | undefined) =>
    Math.hypot(x(p) - x(ring[0]), z(p) - z(ring[0]));
  let far = 0;
  ring.forEach((p, i) => {
    if (away(p) > away(ring[far])) far = i;
  });
  const keep = new Set([0, far]);
  const spans: [number, number][] = [
    [0, far],
    [far, n],
  ];
  for (let span = spans.pop(); span; span = spans.pop()) {
    const [a, b] = span;
    let [most, at] = [stray, -1];
    for (let i = a + 1; i < b; i++) {
      const off = offLine(ring[i], ring[a], ring[b % n]);
      if (off > most) [most, at] = [off, i];
    }
    if (at < 0) continue;
    keep.add(at);
    spans.push([a, at], [at, b]);
  }
  return ring.filter((_, i) => keep.has(i));
}

/** How far `p` lies from the line between `a` and `b`. */
function offLine(
  p: Ring[number] | undefined,
  a: Ring[number] | undefined,
  b: Ring[number] | undefined,
) {
  const [dx, dz] = [x(b) - x(a), z(b) - z(a)];
  const [px, pz] = [x(p) - x(a), z(p) - z(a)];
  const long = dx * dx + dz * dz;
  const t = long && Math.min(Math.max((px * dx + pz * dz) / long, 0), 1);
  return Math.hypot(px - t * dx, pz - t * dz);
}
