/** A mark's spot on the drawing, and the radius it draws at. */
export interface Spot {
  hash: string;
  x: number;
  z: number;
  r: number;
}

/** Where each mark draws, by hash. Marks nearer than the mean of their
 * radii cover each other (a Gold Skulltula inside a crate, a giver's
 * gifts, a stone by a chest), so each such stack spreads into a ring round
 * its middle, its largest marks just touching. A stack's ring goes by
 * hash, so it never moves between draws. */
export function fanOut(spots: Spot[]): Map<string, [number, number]> {
  const out = new Map<string, [number, number]>();
  const left = [...spots].sort((a, b) => a.hash.localeCompare(b.hash));
  for (let first = left[0]; first; first = left[0]) {
    const stack = left.filter(
      (s) => Math.hypot(s.x - first.x, s.z - first.z) < (s.r + first.r) / 2,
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
    // Neighbours a chord of twice the largest radius apart on the ring.
    const r = Math.max(...stack.map((s) => s.r));
    const ring = r / Math.sin(Math.PI / n);
    stack.forEach((s, i) => {
      const turn = Math.PI + (2 * Math.PI * i) / n;
      out.set(s.hash, [x + ring * Math.cos(turn), z + ring * Math.sin(turn)]);
    });
  }
  return out;
}
