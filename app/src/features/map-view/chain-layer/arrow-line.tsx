import type { Glow } from "@/lib/spoiler/glow";
import { GLOW_INK } from "@/lib/spoiler/glow";
import { cn } from "@/lib/utils";

/** Props for {@link ArrowLine}. */
interface ArrowLineProps {
  from: readonly [number, number];
  to: readonly [number, number];
  glow: Glow;
  /** The radius of the marks it runs between, which it stops short of. */
  r: number;
}

/** An arrow from one mark to another, in the spoiler's colours: solid gold
 * for what's needed, dashed for one option, blue for what a pick unlocks. */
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

  return (
    <g
      data-arrow={glow}
      className={cn("pointer-events-none", GLOW_INK[glow])}
      stroke="currentColor"
    >
      <line
        x1={from[0] + ux * gap}
        y1={from[1] + uz * gap}
        x2={baseX}
        y2={baseZ}
        strokeWidth={r * 0.2}
        strokeDasharray={glow === "any" ? `${r * 0.6} ${r * 0.4}` : undefined}
      />
      <polygon
        points={`${tipX},${tipZ} ${baseX - uz * wing},${baseZ + ux * wing} ${baseX + uz * wing},${baseZ - ux * wing}`}
        fill="currentColor"
        strokeWidth={r * 0.05}
      />
    </g>
  );
}
