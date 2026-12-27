import type { Ability } from "@/bindings";

/** The measuring tool's arithmetic (measuring tools spec): the distances
 * between two points, and what each of Link's abilities makes of them. */

/** x, y (up), z in m, as the backend sends them. A place clicked on the flat
 * map has no height: its y is null. */
export type Point = readonly (number | null)[];

/** How far apart two points are, in m, to the centimetre shown, so what's
 * shown and what's said of it never disagree. */
export interface Distance {
  /** Across the ground. */
  flat: number;
  /** Up, or down below 0. Null where a point has no height. */
  rise: number | null;
  /** Straight there: at least this, the flat distance, with no rise. */
  straight: number;
}

/** What an ability makes of a distance. `close` reaches, past the share
 * logic counts. `unknown` is one its measurement doesn't cover. */
export type Verdict = "reaches" | "close" | "short" | "unknown";

/** How much height still counts as level ground, in m: a guess, where the
 * jumps were measured on level gaps. */
export const LEVEL = 0.3;

const cm = (m: number) => Math.round(m * 100) / 100;

/** How far it is between two points, or null where one isn't known. */
export function distance(from: Point, to: Point): Distance | null {
  const [ax, ay, az] = from;
  const [bx, by, bz] = to;
  if (ax == null || az == null || bx == null || bz == null) return null;
  const flat = Math.hypot(bx - ax, bz - az);
  if (ay == null || by == null)
    return { flat: cm(flat), rise: null, straight: cm(flat) };
  return {
    flat: cm(flat),
    rise: cm(by - ay),
    straight: cm(Math.hypot(flat, by - ay)),
  };
}

/** What `ability` makes of `d`, or null where it has nothing to say: it
 * isn't measured at this age, or it's about water, and Link rides under
 * the surface he swims at. With no rise known, a gap counts as level and a
 * weapon goes by the flat distance. */
export function verdict(ability: Ability, d: Distance): Verdict | null {
  const { against, reach, counts, drop, height } = ability;
  if (reach === null) return null;
  const max = cm(reach);
  const within = (m: number): Verdict => (m <= max ? "reaches" : "short");
  switch (against) {
    case "gap": {
      const rise = d.rise ?? 0;
      if (rise > LEVEL) return "unknown";
      if (d.flat > max) return rise < -LEVEL ? "unknown" : "short";
      return counts !== null && d.flat > cm(counts) ? "close" : "reaches";
    }
    case "leap":
      return drop !== null &&
        d.rise !== null &&
        -d.rise >= cm(drop) &&
        d.flat <= max
        ? "reaches"
        : "unknown";
    case "flat":
      return within(d.flat);
    case "up":
      return d.rise === null ? "unknown" : within(d.rise);
    case "down":
      return d.rise === null ? "unknown" : within(-d.rise);
    case "straight":
      return within(
        d.rise === null
          ? d.flat
          : cm(Math.hypot(d.flat, d.rise - (height ?? 0))),
      );
    case "water":
      return null;
  }
}

/** Whether `ability` reaches across the ground, so a line on the map can
 * show how far. */
export const crosses = ({ against, reach }: Ability) =>
  reach !== null && ["gap", "leap", "flat", "straight"].includes(against);

/** How far across the ground `ability` reaches along the line of `d`,
 * which climbs as it goes. Null for one that doesn't cross ground. */
export function reachAlong(ability: Ability, d: Distance): number | null {
  const { against, reach, height } = ability;
  if (reach === null || !crosses(ability)) return null;
  if (against !== "straight" || d.rise === null) return reach;
  // Where the line leaves the ball of its reach, centred `up` over the
  // start: a share of the whole distance, times its flat part.
  const up = height ?? 0;
  const far = d.flat ** 2 + d.rise ** 2;
  const root = (d.rise * up) ** 2 + far * (reach ** 2 - up ** 2);
  return (d.flat * (d.rise * up + Math.sqrt(root))) / far;
}

/** A length as the tool shows it. */
export const metres = (m: number) => `${m.toFixed(2)} m`;

/** Which way a rise goes, and how far. */
export const climb = (rise: number) =>
  `${metres(Math.abs(rise))} ${rise < 0 ? "down" : "up"}`;

const spot = (p: Point, high: boolean) =>
  p
    .filter((_, i) => high || i !== 1)
    .map((n) => (n ?? 0).toFixed(2))
    .join(", ");

/** One line saying what was measured, for a note or an evidence entry, and
 * whether it was only drawn on the map. */
export const line = (
  { map, child, drawn }: { map: string; child: boolean; drawn: boolean },
  from: Point,
  to: Point,
  d: Distance,
) => {
  const high = d.rise !== null;
  const ends = `${map}, ${child ? "child" : "adult"}, from ${spot(from, high)} to ${spot(to, high)}`;
  const how = `${high ? "" : " (x, z)"}${drawn ? ", drawn on the map" : ""}`;
  const up =
    d.rise === null ? "" : `, ${climb(d.rise)}, ${metres(d.straight)} straight`;
  return `${ends}${how}: ${metres(d.flat)} flat${up}`;
};
