import { RulerEnd } from "@/features/map-view/ruler-end";
import { RulerTicks } from "@/features/map-view/ruler-ticks";
import { holds } from "@/features/map-view/ruler-tool";
import { xz } from "@/lib/map/levels";
import { endOf, type Sheet, startOf, useMeasure } from "@/stores/measure";

/** Props for {@link RulerLine}. */
interface RulerLineProps {
  sheet: Sheet;
  r: number;
}

/** The measurement, where either end is on the map and floor shown: a line
 * between its ends, and the reaches along it. An end on another floor has
 * no handle here. */
export function RulerLine({ sheet, r }: RulerLineProps) {
  const from = useMeasure(startOf);
  const to = useMeasure(endOf);

  const starts = from !== null && holds(sheet, from);
  const ends = to !== null && holds(sheet, to);

  if (!from || !(starts || ends)) return null;

  // Not read yet, he's nowhere to draw to.
  const known = to !== null && to.at.length > 0;
  const [ax, az] = xz({ at: [...from.at] });
  const [bx, bz] = xz({ at: known ? [...to.at] : [...from.at] });

  return (
    <g>
      {known && <RulerTicks ax={ax} az={az} bx={bx} bz={bz} r={r} />}
      <line
        data-ruler-line
        x1={ax}
        y1={az}
        x2={bx}
        y2={bz}
        stroke="var(--color-focus)"
        strokeWidth={r * 0.2}
        className="pointer-events-none"
      />
      {starts && <RulerEnd which="from" x={ax} z={az} r={r} />}
      {ends && known && <RulerEnd which="to" x={bx} z={bz} r={r} />}
    </g>
  );
}
