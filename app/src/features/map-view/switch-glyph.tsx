import { KIND_COLOR } from "@/features/map-view/object-kind";

/** Props for {@link SwitchGlyph}. */
interface SwitchGlyphProps {
  /** Its middle. */
  x: number;
  z: number;
  r: number;
}

/** A plate with its button, as a switch and a door one opens both show. */
export function SwitchGlyph({ x, z, r }: SwitchGlyphProps) {
  return (
    <>
      <rect
        x={x - r * 0.9}
        y={z - r * 0.9}
        width={r * 1.8}
        height={r * 1.8}
        rx={r * 0.3}
        fill="var(--color-surface)"
        stroke={KIND_COLOR.switch}
        strokeWidth={r * 0.25}
      />
      <circle cx={x} cy={z} r={r * 0.45} fill={KIND_COLOR.switch} />
    </>
  );
}
