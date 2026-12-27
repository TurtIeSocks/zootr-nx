import { type ReactNode, useLayoutEffect, useRef } from "react";
import { PlacedAt, useView3d } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";

/** Props for {@link Placed}. */
interface PlacedProps {
  /** Where it stands: x, y (up), z in m. */
  at: Point;
  /** Drawn round 0,0. */
  children: ReactNode;
}

/** A mark put in its place by the map around it. The 3D map moves it
 * itself as the view does, with nothing drawn again. */
export function Placed({ at, children }: PlacedProps) {
  const view = useView3d();

  const el = useRef<SVGGElement>(null);

  const [x, y, z] = at;

  useLayoutEffect(() => {
    const g = el.current;
    if (!view || !g) return;
    return view.follow({
      el: g,
      at: [x, y, z],
      draw: (to) => {
        const p = to([x, y, z]);
        g.style.display = p ? "" : "none";
        if (p) g.setAttribute("transform", `translate(${p[0]} ${p[1]})`);
      },
    });
  }, [view, x, y, z]);

  return (
    <PlacedAt value={at}>
      <g ref={el} transform={view ? undefined : `translate(${x} ${z})`}>
        {children}
      </g>
    </PlacedAt>
  );
}
