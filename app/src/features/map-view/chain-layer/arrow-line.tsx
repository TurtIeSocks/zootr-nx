import { Track } from "@/features/map-view/track";
import type { Point } from "@/lib/map/levels";
import { looped, straight } from "@/lib/map/lines";
import type { Corner } from "@/lib/map/rings";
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
  from: Point;
  to: Point;
  glow: Glow;
  /** The radius of the marks it runs between, which it stops short of. */
  r: number;
}

/** An arrow from one mark to another, solid for what's needed and dashed
 * for one option, on a dark edge so it reads on any picture. */
export function ArrowLine({ from, to, glow, r }: ArrowLineProps) {
  const through = [from, to];
  const line = {
    through,
    draw: (at: Corner[]) => shaft(at, r).line,
    strokeDasharray: glow === "any" ? `${r * 0.6} ${r * 0.4}` : undefined,
  };
  const head = { through, draw: (at: Corner[]) => shaft(at, r).head };

  return (
    <g data-arrow={glow} className="pointer-events-none">
      <g stroke="black" strokeOpacity={0.7} strokeLinejoin="round">
        <Track {...line} strokeWidth={r * 0.4} />
        <Track {...head} fill="black" strokeWidth={r * 0.2} />
      </g>
      <g className={ARROW_INK[glow]} stroke="currentColor">
        <Track {...line} strokeWidth={r * 0.2} />
        <Track {...head} fill="currentColor" strokeWidth={r * 0.05} />
      </g>
    </g>
  );
}

/** The line and the head of an arrow between two marks of radius `r`,
 * which it stops short of: neither where they're too close to show it. */
function shaft([from = [0, 0], to = [0, 0]]: Corner[], r: number) {
  const [dx, dz] = [to[0] - from[0], to[1] - from[1]];
  const len = Math.hypot(dx, dz);
  const gap = r * 1.2;
  const head = r * 0.9;

  if (len < 2 * gap + head) return { line: "", head: "" };

  const [ux, uz] = [dx / len, dz / len];
  const tip: Corner = [to[0] - ux * gap, to[1] - uz * gap];
  const [baseX, baseZ] = [tip[0] - ux * head, tip[1] - uz * head];
  const wing = head * 0.55;

  return {
    line: straight([
      [from[0] + ux * gap, from[1] + uz * gap],
      [baseX, baseZ],
    ]),
    head: looped([
      tip,
      [baseX - uz * wing, baseZ + ux * wing],
      [baseX + uz * wing, baseZ - ux * wing],
    ]),
  };
}
