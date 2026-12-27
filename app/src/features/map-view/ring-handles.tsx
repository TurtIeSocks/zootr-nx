import { type RingActions, RingHandle } from "@/features/map-view/ring-handle";
import type { Corner, Rings } from "@/lib/map/rings";

/** Props for {@link RingHandles}. */
interface RingHandlesProps {
  rings: Rings;
  /** The one ring is still being drawn: its first corner closes it. */
  open?: boolean;
  r: number;
  /** Kept, so a drag redraws only the handles that move. */
  actions: RingActions;
}

/** How long an edge is before it has a handle in its middle, by `r`: a
 * shorter one's would lie on its corners until the map zooms in. */
const ROOM = 2;

/** Each edge of `ring` with room for a handle, by the corner it starts at,
 * with its middle. An open ring has none from its last corner. */
const middles = (ring: Corner[], open: boolean, r: number) =>
  ring.flatMap(([ax, az], i) => {
    const [bx, bz] = ring[i + 1] ?? (open ? undefined : ring[0]) ?? [ax, az];
    const long = Math.hypot(bx - ax, bz - az) > r * ROOM;
    return long ? [{ i, x: (ax + bx) / 2, z: (az + bz) / 2 }] : [];
  });

/** The handles on an outline: one on each corner, and one halfway along
 * each edge, to add a corner there. */
export function RingHandles({
  rings,
  open = false,
  r,
  actions,
}: RingHandlesProps) {
  return rings.map((ring, k) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: a ring is its place in its outline
    <g key={k}>
      {middles(ring, open, r).map((m) => (
        <RingHandle
          key={m.i}
          kind="between"
          ring={k}
          {...m}
          r={r}
          actions={actions}
        />
      ))}
      {ring.map(([x, z], i) => (
        <RingHandle
          // biome-ignore lint/suspicious/noArrayIndexKey: a corner is its place in its ring
          key={i}
          kind={open && i === 0 ? "first" : "corner"}
          ring={k}
          i={i}
          x={x}
          z={z}
          r={r}
          actions={actions}
        />
      ))}
    </g>
  ));
}
