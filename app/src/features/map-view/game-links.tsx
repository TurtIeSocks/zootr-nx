import { useId } from "react";
import type { GameLink } from "@/bindings";
import { useGameLinks } from "@/features/map-view/game-links-data";
import { VIA_COLOR } from "@/features/map-view/rooms";

type Point = [number, number];

/** Props for {@link GameLinks}. */
interface GameLinksProps {
  /** The dungeon's map, by Banc param name. */
  map: string;
  floor: string;
  /** Each room's label point on the floor shown, by its number. */
  labels: Map<number, Point>;
  r: number;
}

/** How far a link's ends stop short of its labels, in pin radii. */
const GAP = 1.6;

/** The curve from `a` to `b` that passes through `p` halfway, trimmed
 * short of both ends, as an SVG path. */
function through(a: Point, p: Point, b: Point, r: number) {
  const c: Point = [2 * p[0] - (a[0] + b[0]) / 2, 2 * p[1] - (a[1] + b[1]) / 2];
  const long = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
  const [t0, t1] = [
    Math.min((r * GAP) / long, 0.3),
    1 - Math.min((r * GAP) / long, 0.3),
  ];
  const at = (s: number, t: number, i: 0 | 1) =>
    (1 - s) * (1 - t) * a[i] +
    ((1 - s) * t + s * (1 - t)) * c[i] +
    s * t * b[i];
  const xy = (s: number, t: number) => `${at(s, t, 0)} ${at(s, t, 1)}`;
  return `M${xy(t0, t0)}Q${xy(t0, t1)} ${xy(t1, t1)}`;
}

/** Each way between two of the game's rooms that leaves from the floor
 * shown (derive from rooms spec, step 2): an arrow from its room's label
 * to the other's, bent through where it crosses, coloured by its way.
 * A way down to a room off this floor ends where it leaves, beside the
 * room's number. */
export function GameLinks({ map, floor, labels, r }: GameLinksProps) {
  const links = useGameLinks(map);

  const marker = useId();

  const ways = links.status === "ok" ? (links.data[floor] ?? []) : [];

  return (
    <g data-game-links>
      <defs>
        <marker
          id={marker}
          viewBox="0 0 10 10"
          refX={8}
          refY={5}
          markerWidth={4}
          markerHeight={4}
          orient="auto-start-reverse"
        >
          <path d="M0 0L10 5L0 10z" fill="context-stroke" />
        </marker>
      </defs>
      {ways.map((l) => (
        <Way
          key={`${l.from}:${l.to}:${l.via}`}
          link={l}
          labels={labels}
          marker={marker}
          r={r}
        />
      ))}
    </g>
  );
}

/** Props for {@link Way}. */
interface WayProps {
  link: GameLink;
  labels: Map<number, Point>;
  marker: string;
  r: number;
}

/** One link's arrow, with its rooms and way on hover. */
function Way({ link, labels, marker, r }: WayProps) {
  const p: Point = [link.at[0] ?? 0, link.at[1] ?? 0];
  const a = labels.get(link.from);
  const b = labels.get(link.to);
  const colour = VIA_COLOR[link.via] ?? "var(--color-ink-muted)";
  const d = a
    ? b
      ? through(a, p, b, r)
      : `M${a[0]} ${a[1]}L${p[0]} ${p[1]}`
    : null;

  if (!d) return null;

  return (
    <g data-via={link.via} className="pointer-events-auto" opacity={0.8}>
      <title>{`${link.from} to ${link.to}: ${link.via}`}</title>
      <path d={d} fill="none" stroke="transparent" strokeWidth={r * 0.8} />
      <path
        d={d}
        fill="none"
        stroke={colour}
        strokeWidth={r * 0.2}
        strokeLinecap="round"
        markerEnd={`url(#${CSS.escape(marker)})`}
      />
      {!b && (
        <text
          x={p[0]}
          y={p[1]}
          dx={r * 0.6}
          fontSize={r * 0.7}
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={r * 0.25}
          paintOrder="stroke"
          fill={colour}
          className="font-semibold"
        >
          {`↓ ${link.to}`}
        </text>
      )}
    </g>
  );
}
