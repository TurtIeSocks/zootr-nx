import { runOf, type Tick, ticksOf } from "@/features/map-view/ruler-marks";
import { RulerNames } from "@/features/map-view/ruler-names";
import { Track } from "@/features/map-view/track";
import type { Point } from "@/lib/map/levels";
import { straight } from "@/lib/map/lines";
import type { Corner } from "@/lib/map/rings";
import { useAge, useDistance, useMeasure } from "@/stores/measure";
import { useUi } from "@/stores/ui";

/** Props for {@link RulerTicks}: the line's ends. */
interface RulerTicksProps {
  from: Point;
  to: Point;
  r: number;
}

/** Each picked ability's reach along the line: a tick and its name, a band
 * where logic stops counting on it, and the line run on faintly to the
 * longest. */
export function RulerTicks({ from, to, r }: RulerTicksProps) {
  const rows = useMeasure((s) => s.rows);
  const picked = useUi((s) => s.measureTicks);

  const age = useAge();
  const d = useDistance();

  // Under a centimetre, the line goes no way.
  if (!rows || !d || d.flat === 0) return null;

  const ticks = ticksOf(rows[age], picked, d);
  const far = ticks.at(-1)?.at ?? 0;
  const run = runOf(from, to);

  return (
    <g className="pointer-events-none">
      {far > d.flat && (
        <Track
          data-ruler-beyond
          through={run.part(d.flat, far)}
          draw={straight}
          fill="none"
          stroke="var(--color-focus)"
          strokeOpacity={0.4}
          strokeWidth={r * 0.15}
          strokeDasharray={`${r * 0.5} ${r * 0.35}`}
        />
      )}
      {ticks.map((t) => (
        <Mark key={t.id} tick={t} run={run} r={r} />
      ))}
      <RulerNames ticks={ticks} run={run} size={r * 1.1} />
    </g>
  );
}

/** How far on along the ground a tick looks to see which way the line goes,
 * in m. */
const ON = 0.2;

/** Props for {@link Mark}. */
interface MarkProps {
  tick: Tick;
  run: ReturnType<typeof runOf>;
  r: number;
}

/** One tick across the line, after the band logic doesn't count on. */
function Mark({ tick: { id, at, counts }, run, r }: MarkProps) {
  return (
    <g data-ruler-tick={id}>
      {counts !== null && (
        <Track
          data-ruler-band
          through={run.part(counts, at)}
          draw={straight}
          fill="none"
          stroke="var(--color-gold)"
          strokeOpacity={0.35}
          strokeWidth={r * 0.9}
        />
      )}
      <Track
        through={[run.at(at), run.at(at + ON)]}
        draw={(line) => across(line, r * 0.7)}
        stroke="var(--color-focus)"
        strokeWidth={r * 0.2}
      />
    </g>
  );
}

/** A stroke across the start of `line`, `half` to each side. */
function across([p = [0, 0], q = p]: Corner[], half: number) {
  const long = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
  const [dx, dy] = [
    ((q[1] - p[1]) / long) * half,
    ((p[0] - q[0]) / long) * half,
  ];
  return straight([
    [p[0] - dx, p[1] - dy],
    [p[0] + dx, p[1] + dy],
  ]);
}
