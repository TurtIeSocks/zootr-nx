import { type ReactNode, use, useLayoutEffect, useRef } from "react";
import { PlacedAt, useView3d } from "@/features/map-view/view-3d";

/** Props for {@link Facing}. */
interface FacingProps {
  /** Which way on the ground, in radians from +x toward +z. */
  way: number;
  /** Drawn round 0,0, facing right. */
  children: ReactNode;
}

/** Part of a mark turned to face a way on the ground, as the map around it
 * shows that way. */
export function Facing({ way, children }: FacingProps) {
  const view = useView3d();
  const [x, y, z] = use(PlacedAt);

  const el = useRef<SVGGElement>(null);

  useLayoutEffect(() => {
    const g = el.current;
    if (!view || !g) return;
    return view.follow({
      el: g,
      draw: (to) => {
        const [a, b] = [
          to([x, y, z]),
          to([x + Math.cos(way), y, z + Math.sin(way)]),
        ];
        if (a && b) g.setAttribute("transform", turn(b[0] - a[0], b[1] - a[1]));
      },
    });
  }, [view, x, y, z, way]);

  return (
    <g
      ref={el}
      transform={view ? undefined : turn(Math.cos(way), Math.sin(way))}
    >
      {children}
    </g>
  );
}

/** Turned to face `(dx, dy)`. */
const turn = (dx: number, dy: number) =>
  `rotate(${(Math.atan2(dy, dx) * 180) / Math.PI})`;
