import { ringsPath } from "@/features/map-view/rooms-data";
import { Track } from "@/features/map-view/track";
import {
  highOf,
  near,
  useStoodAll,
  useView3d,
} from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";

/** Props for {@link RingLine}. */
interface RingLineProps {
  ring: Corner[];
  /** Its last corner isn't joined to its first. */
  open?: boolean;
  /** How high the zone is, for a corner whose own height isn't known. */
  y?: number | null;
  /** How solid its inside is, on the 2D map. */
  fill?: number;
  r: number;
}

/** The line through an outline's corners as it's drawn or changed. */
export function RingLine({ ring, open, y, fill = 0, r }: RingLineProps) {
  const view = useView3d();
  const ys = useStoodAll(ring.map((c) => ({ at: c, on: near(highOf(c, y)) })));

  const look = {
    stroke: "var(--color-focus)",
    strokeWidth: r * 0.15,
    className: "pointer-events-none",
  };

  if (!view) {
    // The path closes the ring, so an open one loses its "Z".
    const d = ringsPath([ring]);
    return (
      <path
        d={open ? d.slice(0, -1) : d}
        fill="var(--color-focus)"
        fillOpacity={fill}
        strokeLinejoin="round"
        {...look}
      />
    );
  }

  const points = ring.map(([x, z], i): Point => [x, ys[i] ?? 0, z]);
  const edges = points.map((b, i) => [points.at(i - 1) ?? b, b]);

  // Edge by edge: one with an end out of sight takes no other along.
  return edges.slice(open ? 1 : 0).map((edge, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: an edge is its place in its ring
    <Track key={i} through={edge} draw={straight} {...look} />
  ));
}

const straight = (at: Corner[]) =>
  `M${at.map(([x, y]) => `${x} ${y}`).join("L")}`;
