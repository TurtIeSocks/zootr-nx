import type { Box, Point } from "@/lib/map/levels";

/** Where on the picture, from -1 to 1 each way: right, then up. */
export type Spot = readonly [number, number];

/** How the 3D map is looked at. */
export interface Sight {
  /** What's in the picture's middle. */
  at: Point;
  /** How far off the eye is, in m. */
  far: number;
  /** Which way the top of the picture faces, in radians from north,
   * growing to the west. */
  yaw: number;
  /** How far it leans from looking straight down, in radians. */
  tilt: number;
}

/** How much the picture takes in from top to bottom, in degrees. */
export const FOV = 40;

/** Half the picture's height at 1 m off. */
export const HALF = Math.tan((FOV * Math.PI) / 360);

/** How a map opens. */
const OPEN = (42 * Math.PI) / 180;

/** The most it leans: past it the ground is a line. */
const LEAN = (85 * Math.PI) / 180;

/** How near the eye comes to what it zooms to, in m, and how far from the
 * map's middle it goes, in pictures of the whole map. */
const NEAR = 2;
const AWAY = 3;

const add = (a: Point, b: Point, k = 1): Point => [
  a[0] + b[0] * k,
  a[1] + b[1] * k,
  a[2] + b[2] * k,
];

const between = (a: Point, b: Point) =>
  Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** The way the picture's right, its top and the eye each lie. */
export function axes({ yaw, tilt }: Sight): [Point, Point, Point] {
  const [sy, cy, st, ct] = [
    Math.sin(yaw),
    Math.cos(yaw),
    Math.sin(tilt),
    Math.cos(tilt),
  ];
  return [
    [cy, 0, -sy],
    [-sy * ct, st, -cy * ct],
    [sy * st, ct, cy * st],
  ];
}

/** Where the eye is. */
export const eye = (s: Sight): Point => add(s.at, axes(s)[2], s.far);

/** `frame` whole, around height `y`, in a picture `aspect` times as wide as
 * it's high. */
export function whole([x, z, w, d]: Box, y: number, aspect: number): Sight {
  const far = Math.max(d, w / aspect) / 2 / HALF;
  return { at: [x + w / 2, y, z + d / 2], far, yaw: 0, tilt: OPEN };
}

/** The point at height `y` under `spot`, none where the picture shows only
 * what's past the horizon or no nearer than the map is wide. */
export function under(
  s: Sight,
  spot: Spot,
  aspect: number,
  y: number,
): Point | null {
  const [right, top, back] = axes(s);
  const way = add(
    add(add([0, 0, 0], back, -1), right, spot[0] * HALF * aspect),
    top,
    spot[1] * HALF,
  );
  const from = eye(s);
  const k = (y - from[1]) / way[1];
  // Past 8 times as far as the middle, a pixel's drag would throw the map.
  return k > 0 && k < s.far * 8 ? add(from, way, k) : null;
}

/** `s` moved so that `held` shows at `spot`. */
export function dragged(
  s: Sight,
  held: Point,
  spot: Spot,
  aspect: number,
): Sight {
  const now = under(s, spot, aspect, held[1]);
  if (!now) return s;
  return { ...s, at: add(s.at, add(held, now, -1)) };
}

/** `s` with the eye `k` times as far from `about`, which stays where it
 * shows. `home` is the whole map. */
export function zoomed(s: Sight, about: Point, k: number, home: Sight): Sight {
  const off = between(eye(s), about);
  const by = Math.max(k, Math.min(1, NEAR / off));
  const next = {
    ...s,
    at: add(about, add(s.at, about, -1), by),
    far: s.far * by,
  };
  const away = between(eye(next), home.at);
  return by > 1 && away > home.far * AWAY ? s : next;
}

/** `tilt` as far as the picture leans. */
const leant = (tilt: number) => Math.min(Math.max(tilt, 0), LEAN);

/** `s` turned by `yaw` and leant by `tilt`. */
export const turned = (s: Sight, yaw: number, tilt: number): Sight => ({
  ...s,
  yaw: s.yaw + yaw,
  tilt: leant(s.tilt + tilt),
});

/** `s`, the same picture, about the point `at` in its middle. */
export const about = (s: Sight, at: Point): Sight => ({
  ...s,
  at,
  far: between(eye(s), at),
});

/** `s` as the game's camera looks at `at`: facing its `yaw`, and leant by
 * its `pitch`, both in radians. With no pitch, `s` leans as it did. */
export const facing = (
  s: Sight,
  at: Point,
  yaw: number,
  pitch?: number,
): Sight => ({
  ...s,
  at,
  // The game's yaw is from south, growing to the east.
  yaw: yaw + Math.PI,
  tilt: pitch === undefined ? s.tilt : leant(Math.PI / 2 + pitch),
});

/** How near a glide comes before it's there: in radians, and in pictures. */
const THERE = 0.0005;

/** `s` moved `k` of the way to where `to` looks from, turning the short way
 * round and no nearer or farther: `to` itself once there, and what it looks
 * at when that's out of the picture. */
export function glided(s: Sight, to: Sight, k: number): Sight {
  const turn = Math.PI * 2;
  const way = (((to.yaw - s.yaw) % turn) + turn * 1.5) % turn;
  const yaw = way - Math.PI;
  const [tilt, off] = [to.tilt - s.tilt, between(s.at, to.at)];
  const end = { ...to, far: s.far };
  if (Math.max(Math.abs(yaw), Math.abs(tilt), off / s.far) < THERE) return end;
  return {
    far: s.far,
    at: off > s.far ? to.at : add(s.at, add(to.at, s.at, -1), k),
    yaw: s.yaw + yaw * k,
    tilt: s.tilt + tilt * k,
  };
}

/** `s` straight down, north up. */
export const northUp = (s: Sight): Sight => ({ ...s, yaw: 0, tilt: 0 });
