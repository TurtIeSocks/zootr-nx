import type {
  GroundFloor,
  GroundPiece,
  MapGround,
  MapSkins,
  SkinRun,
} from "@/bindings";

/** A ground's triangles, as its path serves them. */
export interface Body {
  /** x, y, z of each point. */
  points: Float32Array<ArrayBuffer>;
  /** Each triangle's three points. */
  corners: Uint32Array<ArrayBuffer>;
  /** x, y, z of each water triangle's corners. */
  waters: Float32Array<ArrayBuffer>;
  /** Where each of a dungeon's floors is, a byte a cell. */
  plans: Uint8Array<ArrayBuffer>;
}

/** What a ground's pieces look like, as their path serves it. */
export interface Skins {
  points: Float32Array<ArrayBuffer>;
  /** Where each point is on its picture. */
  uvs: Float32Array<ArrayBuffer>;
  corners: Uint32Array<ArrayBuffer>;
  /** Each point's picture. */
  paints: Uint16Array<ArrayBuffer>;
  /** The pictures' pixels, RGBA. */
  pictures: Uint8Array<ArrayBuffer>;
}

const sum = (parts: { triangles: number }[]) =>
  parts.reduce((n, p) => n + p.triangles, 0);

/** The parts of `body`, which `head` says the sizes of. */
export function split(head: MapGround, body: ArrayBuffer): Body {
  const points = head.points * 3;
  const corners = sum(head.pieces) * 3;
  const waters = sum(head.waters) * 9;
  const [across, down] = head.plans?.size ?? [0, 0];
  const plans = across * down;
  if (body.byteLength !== (points + corners + waters) * 4 + plans)
    throw new Error("The ground came cut short");
  return {
    points: new Float32Array(body, 0, points),
    corners: new Uint32Array(body, points * 4, corners),
    waters: new Float32Array(body, (points + corners) * 4, waters),
    plans: new Uint8Array(body, (points + corners + waters) * 4, plans),
  };
}

/** The parts of `body`, which `head` says the sizes of. */
export function splitSkins(head: MapSkins, body: ArrayBuffer): Skins {
  const { points, pictures, side } = head;
  const corners = sum(head.skins) * 3;
  const pixels = pictures * side * side * 4;
  if (body.byteLength !== points * 22 + corners * 4 + pixels)
    throw new Error("The walls came cut short");
  const paints = points * 20 + corners * 4;
  return {
    points: new Float32Array(body, 0, points * 3),
    uvs: new Float32Array(body, points * 12, points * 2),
    corners: new Uint32Array(body, points * 20, corners),
    paints: new Uint16Array(body, paints, points),
    pictures: new Uint8Array(body, paints + points * 2, pixels),
  };
}

/** Where the corners of `runs` lie whose pieces are `there`. */
export const runsThere = (runs: SkinRun[], there: boolean[]) =>
  runs
    .filter((r) => there[r.piece])
    .map((r) => ({ start: r.from * 3, count: r.triangles * 3 }));

/** Where the corners of the pieces that are `there` lie: those Link sees, or
 * those he doesn't. */
export function runs(pieces: GroundPiece[], there: boolean[], unseen: boolean) {
  let start = 0;
  return pieces.flatMap((p, i) => {
    const run = { start, count: p.triangles * 3 };
    start += run.count;
    return there[i] && p.unseen === unseen ? [run] : [];
  });
}

/** The corners of the waters that are there, each `lifts` above where it's
 * placed, none for one that isn't, and how deep the water under each is. */
export function shownWaters(
  head: MapGround,
  waters: Float32Array,
  lifts: (number | null)[],
) {
  const shown = head.waters.filter((_, i) => lifts[i] != null);
  const points = new Float32Array(sum(shown) * 9);
  const deep = new Float32Array(sum(shown) * 3);
  let [from, to] = [0, 0];
  for (const [i, w] of head.waters.entries()) {
    const size = w.triangles * 9;
    const up = lifts[i];
    if (up != null) {
      points.set(waters.subarray(from, from + size), to);
      for (let y = to + 1; y < to + size; y += 3)
        points[y] = (points[y] ?? 0) + up;
      // Its bottom stays.
      deep.fill((w.deep ?? 0) + up, to / 3, (to + size) / 3);
      to += size;
    }
    from += size;
  }
  return { points, deep };
}

/** From how low to how high a floor goes, in m: no end where nothing is
 * under or over it. */
export interface Band {
  /** Which floor it is, the lowest 0: -1 for all of them. */
  at: number;
  low: number | undefined;
  high: number | undefined;
}

/** How high floor `label` of `floors` goes, the lowest first: everywhere,
 * for none. */
export function bandOf(floors: GroundFloor[], label: string | null): Band {
  const at = floors.findIndex((f) => f.label === label);
  return {
    at,
    low: floors[at - 1]?.top ?? undefined,
    high: floors[at]?.top ?? undefined,
  };
}

/** Height `y` where it's within `band`, none past its ends. */
export const within = (
  { low, high }: Pick<Band, "low" | "high">,
  y: number | undefined,
) =>
  y !== undefined &&
  y > (low ?? Number.NEGATIVE_INFINITY) &&
  y < (high ?? Number.POSITIVE_INFINITY)
    ? y
    : undefined;

/** The floor of `floors`, the lowest first, that `y` is on. */
export const floorAt = (floors: GroundFloor[], y: number) =>
  floors.find((f) => f.top === null || y < f.top) ?? null;
