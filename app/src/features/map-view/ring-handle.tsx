import { memo, useRef } from "react";
import { Placed } from "@/features/map-view/placed";
import { snapAt } from "@/features/map-view/snapped";
import { useDrag } from "@/features/map-view/use-drag";
import { useSpot } from "@/features/map-view/use-spot";
import { near, useStood, useView3d } from "@/features/map-view/view-3d";
import type { Corner, Rings } from "@/lib/map/rings";
import { cn } from "@/lib/utils";

/** What the handles on an outline do to it. */
export interface RingActions {
  /** What they do while corner `i` of ring `ring` is dragged, where that's
   * more: it takes the corners of other zones there along. */
  grab?: (ring: number, i: number) => RingActions;
  /** Moves corner `i` of ring `ring` to `p`: a drag's `first` move, or a
   * later one. */
  move: (ring: number, i: number, p: Corner, first: boolean) => void;
  /** Adds a corner at `p` after corner `i` of ring `ring`. */
  split: (ring: number, i: number, p: Corner) => void;
  /** The corner moved, or `added`, is let go. */
  drop?: (added: boolean) => void;
  /** Deletes corner `i` of ring `ring`. */
  cut: (ring: number, i: number) => void;
  /** Closes the ring being drawn. */
  close?: () => void;
  /** The outlines a corner snaps to as it's dragged. */
  borders: () => Rings[];
}

/** A corner, the first one of a ring being drawn, which closes it, or the
 * middle of an edge, where a corner goes in. */
type HandleKind = "corner" | "first" | "between";

const LOOKS = {
  corner: {
    r: 0.5,
    fill: "var(--color-surface)",
    stroke: "var(--color-focus)",
  },
  first: { r: 0.7, fill: "var(--color-focus)", stroke: "var(--color-focus)" },
  // Its clear stroke takes the pointer too: it's small to hit.
  between: { r: 0.36, fill: "var(--color-focus)", stroke: "transparent" },
};

/** Props for {@link RingHandle}. */
interface RingHandleProps {
  /** Its ring's place in the outline. */
  ring: number;
  /** Its corner's place in the ring, or that of the corner before it. */
  i: number;
  x: number;
  z: number;
  /** About how high it is, for the 3D map. */
  y: number;
  r: number;
  kind: HandleKind;
  /** Kept, so a drag redraws only the handles that move. */
  actions: RingActions;
}

/** A handle on an outline, on the ground its corner is on. */
export const RingHandle = memo(function RingHandle(handle: RingHandleProps) {
  const { x, z, y } = handle;

  const high = useStood([x, z], near(y));

  return (
    <Placed at={[x, high, z]}>
      <Handle {...handle} high={high} />
    </Placed>
  );
});

/** The handle itself: a corner drags, snapping to other zones'
 * borders, and a right-click deletes it. Zones that share a corner drag it
 * together, unless Alt is held as the drag begins.
 * One between two corners adds one there, on a click or a drag. The map
 * takes none of it for a pan, a click or a double-click. */
function Handle({
  ring,
  i,
  x,
  z,
  y,
  r,
  kind,
  actions,
  high,
}: RingHandleProps & { high: number }) {
  const view = useView3d();
  const spot = useSpot();

  // What the drag does, from its first move to its last.
  const held = useRef(actions);

  const { dragged, handlers } = useDrag({
    move: (e, p, _, first) => {
      if (first) {
        const alone = between || e.altKey;
        held.current = (!alone && actions.grab?.(ring, i)) || actions;
      }
      const at = snapAt({ e, spot }, p, held.current.borders()) ?? p;
      if (between && first) actions.split(ring, i, at);
      else held.current.move(ring, between ? i + 1 : i, at, first);
    },
    drop: () => held.current.drop?.(between),
    high,
  });

  const between = kind === "between";
  const look = LOOKS[kind];

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer; the keys undo a corner
    <circle
      {...{ [between ? "data-between" : "data-corner"]: `${ring}:${i}` }}
      r={r * look.r}
      fill={look.fill}
      stroke={look.stroke}
      strokeWidth={r * (between ? 0.5 : 0.15)}
      className={cn(
        "pointer-events-auto cursor-pointer",
        between && "[fill-opacity:0.8] hover:[fill-opacity:1]",
      )}
      onClick={(e) => {
        e.stopPropagation();
        if (dragged.current) return;
        if (kind === "first") actions.close?.();
        if (!between) return;
        actions.split(ring, i, view ? [x, z, y] : [x, z]);
        actions.drop?.(true);
      }}
      onDoubleClick={(e) => e.stopPropagation()}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        if (!between) actions.cut(ring, i);
      }}
      {...handlers}
    />
  );
}
