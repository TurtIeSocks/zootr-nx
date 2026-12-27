import * as THREE from "three";
import type { Stage } from "@/features/map-view/ground/stage";
import type { Point } from "@/lib/map/levels";

/** A stage that draws nothing, for tests: a point shows at its x and z, one
 * with a y under 0 is behind ground, and the ground under a spot is what
 * `ground` says. */
export function fakeStage(ground: () => Point | null = () => null) {
  const el = document.createElement("div");
  const canvas = document.createElement("canvas");
  el.append(canvas);
  document.body.append(el);
  const placing = new Set<() => void>();
  const taking = new Set<(e: PointerEvent) => boolean>();
  const on = <T>(all: Set<T>, one: T) => {
    all.add(one);
    return () => {
      all.delete(one);
    };
  };
  let shift = 0;
  const stage = {
    el,
    canvas,
    scene: new THREE.Scene(),
    cut: new THREE.Plane(),
    placed: (tell: () => void) => on(placing, tell),
    clicks: (take: (e: PointerEvent) => boolean) => on(taking, take),
    clicked: (e: PointerEvent) => [...taking].some((take) => take(e)),
    repaint: () => {},
    project: ([x, y, z]: Point) => (y > 100 ? null : [x + shift, z]),
    hidden: (points: Point[]) => points.map((p) => p[1] < 0),
    hit: () => {
      const at = ground();
      return at && { at, slope: 0 };
    },
  };
  return {
    stage: stage as unknown as Stage,
    /** Moves the view right by `by` pixels. */
    move(by: number) {
      shift += by;
      for (const tell of placing) tell();
    },
  };
}
