import { useRef } from "react";
import { toWorld } from "@/features/map-view/use-zoom";
import { drag, release, shown, useMeasure } from "@/stores/measure";
import { useShell } from "@/stores/shell";

/** Props for {@link RulerEnd}. */
interface RulerEndProps {
  which: "from" | "to";
  x: number;
  z: number;
  r: number;
}

/** An end of the measurement. One drawn on the map drags while the ruler
 * is out, which the map doesn't take for a pan. One from the game is a
 * reading, and stays. */
export function RulerEnd({ which, x, z, r }: RulerEndProps) {
  const drawn = useMeasure((s) => shown(s)?.drawn);
  const placing = useMeasure((s) => s.placing);
  const out = useShell((s) => s.pages?.ruler);

  const held = useRef(false);

  const loose = drawn && out && !placing;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer; a new measurement is two clicks
    <circle
      data-ruler-end={which}
      cx={x}
      cy={z}
      r={r * 0.5}
      fill={drawn ? "var(--color-surface)" : "var(--color-focus)"}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.2}
      className={
        loose ? "pointer-events-auto cursor-move" : "pointer-events-none"
      }
      onClick={(e) => e.stopPropagation()}
      onPointerDown={(e) => {
        if (!loose) return;
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        held.current = true;
      }}
      onPointerMove={(e) => {
        if (!held.current) return;
        e.stopPropagation();
        const p = toWorld(
          e.currentTarget.ownerSVGElement,
          e.clientX,
          e.clientY,
        );
        if (p) drag(which, p);
      }}
      onPointerUp={(e) => {
        if (!held.current) return;
        e.stopPropagation();
        held.current = false;
        e.currentTarget.releasePointerCapture(e.pointerId);
        release();
      }}
    />
  );
}
