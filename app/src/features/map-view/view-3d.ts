import { createContext, use, useEffect, useState } from "react";
import type { DevRoom, MapLevel, MapShape } from "@/bindings";
import type { Point } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";

/** Where a point of the map shows in the picture, in pixels: none for one
 * behind the eye or cut away. */
export type Projector = (p: Point) => Corner | null;

/** Something drawn over the 3D map, put in place again as the view moves. */
export interface Follower {
  el: SVGElement;
  /** Where it stands, faint while ground is in front of it: none for part
   * of a mark that fades whole. */
  at?: Point;
  draw: (to: Projector) => void;
}

/** How a shape on the ground looks. */
export interface Look {
  color: string;
  /** How solid its floor's tint is, and while the pointer is on it. */
  fill: number;
  lift?: number;
  /** Its border's width in pixels, and how solid it is. */
  line: number;
  lineOpacity: number;
  dashed: boolean;
}

/** A shape on the ground. */
export interface Laid {
  /** Lays `shape` out in place of the last, which shows until it's in. One
   * that `takes` them gets the pointer's events. */
  shape: (shape: MapShape, takes: boolean) => void;
  look: (look: Look) => void;
  drop: () => void;
}

/** What the 3D map does for what's drawn on it. The 2D map has none. */
export interface View3d {
  /** Draws `f` now, and whenever the view moves. Returns what stops it. */
  follow: (f: Follower) => () => void;
  /** Lays a shape over the ground, once it has one. `el` stands for it: it's
   * put where the pointer came onto the shape. */
  lay: (el: SVGGElement) => Laid;
  /** How high `at` (x, z) is on the floors `on` means. */
  stand: (at: [number, number], on: MapLevel) => Promise<number>;
  /** The ground under `(cx, cy)` of the page, or with `y` where it would be
   * at that height. None where there's none. */
  spot: (cx: number, cy: number, y?: number) => Corner | null;
  /** The ground there, or by it at that height where it's too steep to stand
   * on: where a zone's corner or paint goes. */
  footing: (cx: number, cy: number) => Corner | null;
  /** The dungeon floor height `y` is on: none off a dungeon. */
  floorAt: (y: number) => string | null;
  /** What a pin's radius stands for where a mark is laid out in m. */
  metres: number;
}

export const View3dContext = createContext<View3d | null>(null);

/** Where the mark around the caller stands. */
export const PlacedAt = createContext<Point>([0, 0, 0]);

/** The 3D map around the caller, none on the 2D one. */
export const useView3d = () => use(View3dContext);

/** Pin radius `r` in m, for what's laid out on the ground: a pin's own is
 * in pixels in 3D. */
export function useMetres(r: number) {
  const view = useView3d();

  return view?.metres ?? r;
}

/** The dungeon floor a click at `p` is on: in 3D the one there, and on the
 * flat map `floor`, the one shown. None off a dungeon. */
export const floorOn = (
  view: View3d | null,
  p: Corner | undefined,
  floor: string | null,
) =>
  view && floor !== null && p?.[2] !== undefined
    ? (view.floorAt(p[2]) ?? floor)
    : floor;

/** The floor nearest height `y`. */
export const near = (y: number | null | undefined): MapLevel => ({
  near: y ?? 0,
});

/** A height over any floor: the nearest one is the highest. */
const TOP = 1e5;

/** About how high corner `c` of an outline is: `y` where that isn't known,
 * or else over it all. */
export const highOf = (c: Corner, y?: number | null) => c[2] ?? y ?? TOP;

/** How far from a floor a spot on the ground may be to be on it, in m:
 * what's read back of the ground is a little off. */
export const GIVE = 0.3;

/** The floor a zone takes at each spot of it, by how high its corners are,
 * or where one's isn't known the floor nearest `y`. */
export const zoneFloor = (
  heights: DevRoom["heights"],
  y: number | null,
): MapLevel =>
  heights.length > 0 && heights.flat().every((h) => h !== null)
    ? { corners: heights }
    : near(y);

/** A spot of the map known from above, and the floors it may stand on. */
interface Standing {
  at: readonly [x: number, z: number, y?: number];
  on: MapLevel;
}

/** How high each of `spots` is. Until that's known it's as high as it was,
 * where only its place changed, or else as its floor's name says, and
 * nowhere if that says no height. The 2D map has no use for it, and asks
 * nothing. */
export function useStoodAll(spots: Standing[]): number[] {
  const view = useView3d();

  const [found, setFound] = useState<{ on: string; ys: number[] } | null>(null);

  const key = view && JSON.stringify(spots);
  const had = view && found?.on === floorsOf(spots) ? found.ys : [];

  useEffect(() => {
    if (!view || !key) return;
    const asked = JSON.parse(key) as Standing[];
    let live = true;
    Promise.all(asked.map((s) => view.stand([s.at[0], s.at[1]], s.on)))
      .then((ys) => live && setFound({ on: floorsOf(asked), ys }))
      // The ground's own load says what's wrong.
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [view, key]);

  return spots.map(
    ({ on }, i) => had[i] ?? on.near ?? on.between?.[1] ?? Number.NaN,
  );
}

const floorsOf = (spots: Standing[]) => JSON.stringify(spots.map((s) => s.on));

/** How high `at` (x, z) is on the floors `on` means, as {@link useStoodAll}
 * says. */
export const useStood = (at: Standing["at"], on: MapLevel) =>
  useStoodAll([{ at, on }])[0] ?? Number.NaN;

/** How far from an arrow's end the floor it's on may be, in m. */
const OFF = 2;

/** How high an arrow's end at `at` is, about `high`: on the floor there, or
 * at `high` itself where that floor is far off, as past a cliff's rim. */
export function useEndHigh(at: Standing["at"], high: number) {
  const stood = useStood(at, near(high));

  return Math.abs(stood - high) > OFF ? high : stood;
}
