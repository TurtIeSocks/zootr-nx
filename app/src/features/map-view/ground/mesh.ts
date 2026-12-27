import type { GroundPiece, MapGround } from "@/bindings";

/** A ground's triangles, as its path serves them. */
export interface Body {
  /** x, y, z of each point. */
  points: Float32Array<ArrayBuffer>;
  /** Each triangle's three points. */
  corners: Uint32Array<ArrayBuffer>;
  /** x, y, z of each water triangle's corners. */
  waters: Float32Array<ArrayBuffer>;
}

const sum = (parts: { triangles: number }[]) =>
  parts.reduce((n, p) => n + p.triangles, 0);

/** The parts of `body`, which `head` says the sizes of. */
export function split(head: MapGround, body: ArrayBuffer): Body {
  const points = head.points * 3;
  const corners = sum(head.pieces) * 3;
  const waters = sum(head.waters) * 9;
  if (body.byteLength !== (points + corners + waters) * 4)
    throw new Error("The ground came cut short");
  return {
    points: new Float32Array(body, 0, points),
    corners: new Uint32Array(body, points * 4, corners),
    waters: new Float32Array(body, (points + corners) * 4, waters),
  };
}

/** Where the shown pieces' corners lie: those Link sees, or those he
 * doesn't. */
export function runs(pieces: GroundPiece[], unseen: boolean) {
  let start = 0;
  return pieces.flatMap((p) => {
    const run = { start, count: p.triangles * 3 };
    start += run.count;
    return p.shown && p.unseen === unseen ? [run] : [];
  });
}

/** The shown waters' corners, and how deep the water under each is. */
export function shownWaters(head: MapGround, waters: Float32Array) {
  const shown = head.waters.filter((w) => w.shown);
  const points = new Float32Array(sum(shown) * 9);
  const deep = new Float32Array(sum(shown) * 3);
  let [from, to] = [0, 0];
  for (const w of head.waters) {
    const size = w.triangles * 9;
    if (w.shown) {
      points.set(waters.subarray(from, from + size), to);
      deep.fill(w.deep ?? 0, to / 3, (to + size) / 3);
      to += size;
    }
    from += size;
  }
  return { points, deep };
}
