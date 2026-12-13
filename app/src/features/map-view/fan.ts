/** A pin's spot on the drawing. */
interface Spot {
  hash: string;
  x: number;
  z: number;
}

/** Where each pin draws, by hash. Pins nearer than a pin's radius `r`
 * cover each other (a Gold Skulltula inside a crate, a giver's gifts), so
 * each such stack spreads into a ring round its middle, neighbours just
 * touching. A stack's ring goes by hash, so it never moves between draws. */
export function fanOut(
  spots: Spot[],
  r: number,
): Map<string, [number, number]> {
  const out = new Map<string, [number, number]>();
  const left = [...spots].sort((a, b) => a.hash.localeCompare(b.hash));
  for (let first = left[0]; first; first = left[0]) {
    const stack = left.filter(
      (s) => Math.hypot(s.x - first.x, s.z - first.z) < r,
    );
    for (const s of stack) left.splice(left.indexOf(s), 1);
    if (stack.length === 1) {
      out.set(first.hash, [first.x, first.z]);
      continue;
    }
    const n = stack.length;
    const [x, z] = [
      stack.reduce((sum, s) => sum + s.x, 0) / n,
      stack.reduce((sum, s) => sum + s.z, 0) / n,
    ];
    // Neighbours a chord of 2r apart on the ring.
    const ring = r / Math.sin(Math.PI / n);
    stack.forEach((s, i) => {
      const turn = Math.PI + (2 * Math.PI * i) / n;
      out.set(s.hash, [x + ring * Math.cos(turn), z + ring * Math.sin(turn)]);
    });
  }
  return out;
}
