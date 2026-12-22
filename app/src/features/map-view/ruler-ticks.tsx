import {
  type Label,
  labelsOf,
  steep,
  type Tick,
  ticksOf,
} from "@/features/map-view/ruler-marks";
import { useAge, useDistance, useMeasure } from "@/stores/measure";
import { useUi } from "@/stores/ui";

/** Props for {@link RulerTicks}: the line's ends on the ground. */
interface RulerTicksProps {
  ax: number;
  az: number;
  bx: number;
  bz: number;
  r: number;
}

/** Each picked ability's reach along the line: a tick and its name, a band
 * where logic stops counting on it, and the line run on faintly to the
 * longest. Drawn along x from the start, then turned to the line's way. */
export function RulerTicks({ ax, az, bx, bz, r }: RulerTicksProps) {
  const rows = useMeasure((s) => s.rows);
  const picked = useUi((s) => s.measureTicks);

  const age = useAge();
  const d = useDistance();

  // Under a centimetre, the line goes no way.
  if (!rows || !d || d.flat === 0) return null;

  const ticks = ticksOf(rows[age], picked, d);
  const far = ticks.at(-1)?.at ?? 0;
  const size = r * 1.1;
  const turn = Math.atan2(bz - az, bx - ax);

  return (
    <g className="pointer-events-none">
      <g transform={`translate(${ax} ${az}) rotate(${(turn * 180) / Math.PI})`}>
        {far > d.flat && (
          <line
            data-ruler-beyond
            x1={d.flat}
            x2={far}
            stroke="var(--color-focus)"
            strokeOpacity={0.4}
            strokeWidth={r * 0.15}
            strokeDasharray={`${r * 0.5} ${r * 0.35}`}
          />
        )}
        {ticks.map((t) => (
          <Mark key={t.id} tick={t} r={r} />
        ))}
      </g>
      {labelsOf(ticks, size, turn).map((l) => (
        <Name
          key={l.text}
          label={l}
          x={ax + l.at * Math.cos(turn)}
          z={az + l.at * Math.sin(turn)}
          turn={turn}
          size={size}
        />
      ))}
    </g>
  );
}

/** One tick across the line, after the band logic doesn't count on. */
function Mark({ tick: { id, at, counts }, r }: { tick: Tick; r: number }) {
  return (
    <g data-ruler-tick={id}>
      {counts !== null && (
        <rect
          data-ruler-band
          x={counts}
          y={-r * 0.45}
          width={at - counts}
          height={r * 0.9}
          fill="var(--color-gold)"
          fillOpacity={0.35}
        />
      )}
      <line
        x1={at}
        x2={at}
        y1={-r * 0.7}
        y2={r * 0.7}
        stroke="var(--color-focus)"
        strokeWidth={r * 0.2}
      />
    </g>
  );
}

/** Props for {@link Name}. */
interface NameProps {
  label: Label;
  x: number;
  z: number;
  /** The line's way, in radians. */
  turn: number;
  size: number;
}

/** A label, upright beside the line: over a flat one, right of a steep
 * one. */
function Name({ label, x, z, turn, size }: NameProps) {
  const beside = steep(turn);

  return (
    <text
      x={beside ? x + size : x}
      y={beside ? z : z - size * 1.2}
      fontSize={size}
      textAnchor={beside ? "start" : "middle"}
      dominantBaseline="central"
      stroke="var(--color-surface)"
      strokeWidth={size * 0.3}
      paintOrder="stroke"
      fill="var(--color-ink)"
      className="font-semibold"
    >
      {label.text}
    </text>
  );
}
