import type { Point } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";

/** The middle of `points`. */
export function middle(points: Point[]): Point {
  const mean = (k: 0 | 1 | 2) =>
    points.reduce((sum, p) => sum + p[k], 0) / (points.length || 1);
  return [mean(0), mean(1), mean(2)];
}

/** The path through `at`, one after another. */
export const straight = (at: Corner[]) =>
  `M${at.map(([x, z]) => `${x} ${z}`).join("L")}`;

/** The same, back to its start. */
export const looped = (at: Corner[]) => `${straight(at)}Z`;
