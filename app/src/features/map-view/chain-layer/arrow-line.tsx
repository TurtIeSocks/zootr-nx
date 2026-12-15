import type { Glow } from "@/lib/spoiler/glow";

/** The map's own colours, off the gold and green of its pictures: cyan
 * for what's needed, magenta for one option, white for what a pick
 * unlocks. The spoiler's cards keep their gold. */
const ARROW_INK: Record<Glow, string> = {
  all: "text-cyan-400",
  any: "text-fuchsia-400",
  unlocked: "text-white",
};

/** Props for {@link ArrowLine}. */
interface ArrowLineProps {
  from: readonly [number, number];
  to: readonly [number, number];
  glow: Glow;
  /** The radius of the marks it runs between, which it stops short of. */
  r: number;
}

/** An arrow from one mark to another, solid for what's needed and dashed
 * for one option, on a dark edge so it reads on any picture. */
export function ArrowLine({ from, to, glow, r }: ArrowLineProps) {
  const [dx, dz] = [to[0] - from[0], to[1] - from[1]];
  const len = Math.hypot(dx, dz);
  const gap = r * 1.2;
  const head = r * 0.9;

  // Too close to show a line between them.
  if (len < 2 * gap + head) return null;

  const [ux, uz] = [dx / len, dz / len];
  const [tipX, tipZ] = [to[0] - ux * gap, to[1] - uz * gap];
  const [baseX, baseZ] = [tipX - ux * head, tipZ - uz * head];
  const wing = head * 0.55;

  const line = (width: number) => (
    <line
      x1={from[0] + ux * gap}
      y1={from[1] + uz * gap}
      x2={baseX}
      y2={baseZ}
      strokeWidth={width}
      strokeDasharray={glow === "any" ? `${r * 0.6} ${r * 0.4}` : undefined}
    />
  );
  const points = `${tipX},${tipZ} ${baseX - uz * wing},${baseZ + ux * wing} ${baseX + uz * wing},${baseZ - ux * wing}`;

  return (
    <g data-arrow={glow} className="pointer-events-none">
      <g stroke="black" strokeOpacity={0.7} strokeLinejoin="round">
        {line(r * 0.4)}
        <polygon points={points} fill="black" strokeWidth={r * 0.2} />
      </g>
      <g className={ARROW_INK[glow]} stroke="currentColor">
        {line(r * 0.2)}
        <polygon points={points} fill="currentColor" strokeWidth={r * 0.05} />
      </g>
    </g>
  );
}
