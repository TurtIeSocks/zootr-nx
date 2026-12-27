import { RulerEnd } from "@/features/map-view/ruler-end";
import { RulerTicks } from "@/features/map-view/ruler-ticks";
import { holds } from "@/features/map-view/ruler-tool";
import { useFloors } from "@/features/map-view/shown-levels";
import { Track } from "@/features/map-view/track";
import {
  highOf,
  near,
  useStoodAll,
  useView3d,
} from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { straight } from "@/lib/map/lines";
import type { Point as Read } from "@/lib/measure";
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

  const a = useStanding(from?.at);
  const b = useStanding(to?.at);
  const floors = useFloors(sheet.floor);

  const starts = from !== null && holds(sheet, from, floors);
  const ends = to !== null && holds(sheet, to, floors);

  if (!a || !(starts || ends)) return null;

  const start = starts && <RulerEnd which="from" at={a} r={r} />;

  if (!b) return start;

  return (
    <g>
      <RulerTicks from={a} to={b} r={r} />
      <Track
        data-ruler-line
        through={[a, b]}
        draw={straight}
        fill="none"
        stroke="var(--color-focus)"
        strokeWidth={r * 0.2}
        className="pointer-events-none"
      />
      {start}
      {ends && <RulerEnd which="to" at={b} r={r} />}
    </g>
  );
}

/** Where the 3D map draws `at`: one from the flat map, which has no height,
 * on the highest floor there. None until that's known, or while Link, at
 * nowhere, isn't read. */
function useStanding([x, y, z]: Read = []): Point | null {
  const view = useView3d();

  const unread = x === undefined;
  const at = [x ?? 0, z ?? 0] as const;
  const sky = near(highOf([...at]));
  const [high = 0] = useStoodAll(y === null ? [{ at, on: sky }] : []);

  if (unread) return null;

  if (y != null || !view) return [at[0], y ?? 0, at[1]];

  return high === sky.near ? null : [at[0], high, at[1]];
}
