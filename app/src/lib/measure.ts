import type { Ability } from "@/bindings";

/** The measuring tool's arithmetic (measuring tools spec): the distances
 * between two points, and what each of Link's abilities makes of them. */

/** x, y (up), z in m, as the backend sends them: a float the game couldn't
 * give is null. */
export type Point = readonly (number | null)[];

/** How far apart two points are, in m, to the centimetre shown, so what's
 * shown and what's said of it never disagree. */
export interface Distance {
  /** Across the ground. */
  flat: number;
  /** Up, or down below 0. */
  rise: number;
  /** Straight there. */
  straight: number;
}

/** What an ability makes of a distance. `close` reaches, past the share
 * logic counts. `unknown` is one its measurement doesn't cover. */
export type Verdict = "reaches" | "close" | "short" | "unknown";

/** How much height still counts as level ground, in m: a guess, where the
 * jumps were measured on level gaps. */
export const LEVEL = 0.3;

const cm = (m: number) => Math.round(m * 100) / 100;

/** How far it is between two points, or null where one isn't whole. */
export function distance(from: Point, to: Point): Distance | null {
  const [ax, ay, az] = from;
  const [bx, by, bz] = to;
  if (ax == null || ay == null || az == null) return null;
  if (bx == null || by == null || bz == null) return null;
  const flat = Math.hypot(bx - ax, bz - az);
  return {
    flat: cm(flat),
    rise: cm(by - ay),
    straight: cm(Math.hypot(flat, by - ay)),
  };
}

/** What `ability` makes of `d`, or null where it has nothing to say: it
 * isn't measured at this age, or it's about water, and Link rides under
 * the surface he swims at. */
export function verdict(ability: Ability, d: Distance): Verdict | null {
  const { against, reach, counts, drop, height } = ability;
  if (reach === null) return null;
  const max = cm(reach);
  const within = (m: number): Verdict => (m <= max ? "reaches" : "short");
  switch (against) {
    case "gap": {
      if (d.rise > LEVEL) return "unknown";
      if (d.flat > max) return d.rise < -LEVEL ? "unknown" : "short";
      return counts !== null && d.flat > cm(counts) ? "close" : "reaches";
    }
    case "leap":
      return drop !== null && -d.rise >= cm(drop) && d.flat <= max
        ? "reaches"
        : "unknown";
    case "flat":
      return within(d.flat);
    case "up":
      return within(d.rise);
    case "down":
      return within(-d.rise);
    case "straight":
      return within(cm(Math.hypot(d.flat, d.rise - (height ?? 0))));
    case "water":
      return null;
  }
}

/** A length as the tool shows it. */
export const metres = (m: number) => `${m.toFixed(2)} m`;

/** Which way a rise goes, and how far. */
export const climb = (rise: number) =>
  `${metres(Math.abs(rise))} ${rise < 0 ? "down" : "up"}`;

const spot = (p: Point) => p.map((n) => n?.toFixed(2) ?? "?").join(", ");

/** One line saying what was measured, for a note or an evidence entry. */
export const line = (
  { map, child, from }: { map: string; child: boolean; from: Point },
  to: Point,
  d: Distance,
) =>
  `${map}, ${child ? "child" : "adult"}, from ${spot(from)} to ${spot(to)}: ` +
  `${metres(d.flat)} flat, ${climb(d.rise)}, ${metres(d.straight)} straight`;
