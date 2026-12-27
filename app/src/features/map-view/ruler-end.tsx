import { Placed } from "@/features/map-view/placed";
import { useDrag } from "@/features/map-view/use-drag";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { drag, release, shown, useMeasure } from "@/stores/measure";
import { useShell } from "@/stores/shell";

/** Props for {@link RulerEnd}. */
interface RulerEndProps {
  which: "from" | "to";
  at: Point;
  r: number;
}

/** An end of the measurement, in its place. */
export function RulerEnd({ at, ...end }: RulerEndProps) {
  return (
    <Placed at={at}>
      <Grip {...end} high={at[1]} />
    </Placed>
  );
}

/** The end itself. One drawn on the map drags while the ruler is out, which
 * the map doesn't take for a pan. One from the game is a reading, and
 * stays. */
function Grip({
  which,
  r,
  high,
}: Omit<RulerEndProps, "at"> & { high: number }) {
  const drawn = useMeasure((s) => shown(s)?.drawn);
  const placing = useMeasure((s) => s.placing);
  const out = useShell((s) => s.pages?.ruler);

  const view = useView3d();
  const { handlers } = useDrag({
    move: (_, p) => drag(which, p, (floor) => floorOn(view, p, floor)),
    drop: release,
    high,
  });

  const loose = drawn && out && !placing;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer; a new measurement is two clicks
    <circle
      data-ruler-end={which}
      r={r * 0.5}
      fill={drawn ? "var(--color-surface)" : "var(--color-focus)"}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.2}
      className={
        loose ? "pointer-events-auto cursor-move" : "pointer-events-none"
      }
      onClick={(e) => e.stopPropagation()}
      {...(loose && handlers)}
    />
  );
}
