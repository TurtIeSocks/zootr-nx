import { useLayoutEffect, useRef } from "react";
import {
  namesOf,
  type runOf,
  type Tick,
} from "@/features/map-view/ruler-marks";
import { type Projector, useView3d } from "@/features/map-view/view-3d";

/** Props for {@link RulerNames}. */
interface RulerNamesProps {
  ticks: Tick[];
  run: ReturnType<typeof runOf>;
  size: number;
}

/** The ticks' names, upright beside the line. Which share one goes by how
 * near they show, so the 3D map says it again as its view moves, and it's
 * written on the page past React. */
export function RulerNames(names: RulerNamesProps) {
  const view = useView3d();

  const el = useRef<SVGGElement>(null);

  const { ticks, size } = names;

  // After every draw, as a track is put in place.
  useLayoutEffect(() => {
    const g = el.current;
    if (!g) return;
    const draw = (to: Projector) => write(g, to, names);
    if (view) return view.follow({ el: g, draw });
    draw(([x, , z]) => [x, z]);
  });

  return (
    <g ref={el}>
      {ticks.map(({ id }) => (
        <text
          key={id}
          fontSize={size}
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={size * 0.3}
          paintOrder="stroke"
          fill="var(--color-ink)"
          className="font-semibold"
        />
      ))}
    </g>
  );
}

/** Writes the names in `g`'s texts where `to` shows them, and none in those
 * left over, or in any with part of the line out of sight. */
function write(
  g: SVGGElement,
  to: Projector,
  { ticks, run, size }: RulerNamesProps,
) {
  const start = to(run.at(0));
  const places = ticks.map((t) => to(run.at(t.at))).filter((p) => p !== null);
  const all = start && places.length === ticks.length;
  const names = all ? namesOf(ticks, start, places, size) : [];
  [...g.children].forEach((text, i) => {
    const { text: says = "", x = 0, y = 0, beside } = names[i] ?? {};
    text.textContent = says;
    text.setAttribute("x", `${x}`);
    text.setAttribute("y", `${y}`);
    text.setAttribute("text-anchor", beside ? "start" : "middle");
  });
}
