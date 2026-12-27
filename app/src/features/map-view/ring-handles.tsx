import { type RingActions, RingHandle } from "@/features/map-view/ring-handle";
import { highOf, useMetres } from "@/features/map-view/view-3d";
import type { Corner, Rings } from "@/lib/map/rings";

/** Props for {@link RingHandles}. */
interface RingHandlesProps {
  rings: Rings;
  /** The one ring is still being drawn: its first corner closes it. */
  open?: boolean;
  /** How high the zone is, for a corner whose own height isn't known. */
  y?: number | null;
  r: number;
  /** Kept, so a drag redraws only the handles that move. */
  actions: RingActions;
}

/** How long an edge is before it has a handle in its middle, by a pin's
 * radius: a shorter one's would lie on its corners until the map zooms in. */
const ROOM = 2;

/** Each edge of `ring` with room for a handle, by the corner it starts at,
 * with its middle. An open ring has none from its last corner. */
const middles = (
  ring: Corner[],
  open: boolean,
  long: number,
  high: (c: Corner) => number,
) =>
  ring.flatMap((a, i) => {
    const b = ring[i + 1] ?? (open ? undefined : ring[0]) ?? a;
    if (Math.hypot(b[0] - a[0], b[1] - a[1]) <= long) return [];
    const [x, z] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    return [{ i, x, z, y: (high(a) + high(b)) / 2 }];
  });

/** The handles on an outline: one on each corner, and one halfway along
 * each edge, to add a corner there. */
export function RingHandles({
  rings,
  open = false,
  y,
  r,
  actions,
}: RingHandlesProps) {
  const long = useMetres(r) * ROOM;

  const high = (c: Corner) => highOf(c, y);

  return rings.map((ring, k) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: a ring is its place in its outline
    <g key={k}>
      {middles(ring, open, long, high).map((m) => (
        <RingHandle
          key={m.i}
          kind="between"
          ring={k}
          {...m}
          r={r}
          actions={actions}
        />
      ))}
      {ring.map((c, i) => (
        <RingHandle
          // biome-ignore lint/suspicious/noArrayIndexKey: a corner is its place in its ring
          key={i}
          kind={open && i === 0 ? "first" : "corner"}
          ring={k}
          i={i}
          x={c[0]}
          z={c[1]}
          y={high(c)}
          r={r}
          actions={actions}
        />
      ))}
    </g>
  ));
}
