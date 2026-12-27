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
  look: (look: Look) => void;
  drop: () => void;
}

/** What the 3D map does for what's drawn on it. The 2D map has none. */
export interface View3d {
  /** Draws `f` now, and whenever the view moves. Returns what stops it. */
  follow: (f: Follower) => () => void;
  /** Lays `shape` over the ground. `el` stands for it: it's put where the
   * pointer came onto the shape, and one that `takes` them gets the
   * pointer's events. */
  lay: (el: SVGGElement, shape: MapShape, takes: boolean) => Laid;
  /** How high `at` (x, z) is on the floors `on` means. */
  stand: (at: Corner, on: MapLevel) => Promise<number>;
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

/** The floor nearest height `y`. */
export const near = (y: number | null | undefined): MapLevel => ({
  near: y ?? 0,
});

/** The floor a zone of `rings` takes at each spot of it, by how high its
 * corners are. While a change to them brings a corner or drops one, it's
 * the floor nearest `y`. */
export const zoneFloor = (
  rings: MapShape["rings"],
  heights: DevRoom["heights"],
  y: number | null,
): MapLevel =>
  rings.length === heights.length &&
  rings.every((ring, i) => ring.length === heights[i]?.length)
    ? { corners: heights }
    : near(y);

/** How high `(x, z)` is on the floors `on` means: the height `on`
 * names until that's known, and no height for one it doesn't, which shows
 * nowhere. The 2D map has no use for it, and asks nothing. */
export function useStood([x, z]: readonly [number, number], on: MapLevel) {
  const view = useView3d();

  const [found, setFound] = useState<{ key: string; y: number } | null>(null);

  const level = JSON.stringify(on);
  const key = `${x},${z},${level}`;

  useEffect(() => {
    if (!view) return;
    let live = true;
    view
      .stand([x, z], JSON.parse(level) as MapLevel)
      .then((y) => live && setFound({ key, y }))
      // The ground's own load says what's wrong.
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [view, x, z, level, key]);

  return found?.key === key
    ? found.y
    : (on.near ?? on.between?.[1] ?? Number.NaN);
}
