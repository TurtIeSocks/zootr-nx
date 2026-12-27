import { useLayoutEffect, useRef } from "react";
import { type Follower, useView3d } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { middle } from "@/lib/map/lines";
import type { Corner } from "@/lib/map/rings";

/** Props for {@link Track}. */
interface TrackProps extends Omit<React.SVGProps<SVGPathElement>, "d" | "ref"> {
  /** What it runs through: x, y (up), z in m. */
  through: Point[];
  /** Its path, once those are put in place on the picture. */
  draw: (at: Corner[]) => string;
}

/** A line between points of the map, put in place by the map around it. The
 * 3D map moves it itself as the view does. */
export function Track({ through, draw, ...look }: TrackProps) {
  const view = useView3d();

  const el = useRef<SVGPathElement>(null);

  // After every draw: both are new each time, and it only puts a line in
  // place.
  useLayoutEffect(() => {
    if (view && el.current)
      return view.follow(following(el.current, through, draw));
  });

  return (
    <path
      ref={el}
      d={view ? undefined : draw(through.map(([x, , z]) => [x, z]))}
      {...look}
    />
  );
}

/** `path` through `through` as `draw` has it, wherever they show. One with
 * an end out of sight has no place to draw to. */
const following = (
  path: SVGPathElement,
  through: Point[],
  draw: TrackProps["draw"],
): Follower => ({
  el: path,
  at: middle(through),
  draw: (to) => {
    const at = through.map(to).filter((p) => p !== null);
    path.setAttribute("d", at.length === through.length ? draw(at) : "");
  },
});
