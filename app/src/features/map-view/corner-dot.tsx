import type { SVGProps } from "react";

/** Props for {@link CornerDot}. */
interface CornerDotProps extends Omit<SVGProps<SVGCircleElement>, "r"> {
  x: number;
  z: number;
  r: number;
  /** The one that closes the ring: bigger, and filled. */
  closes?: boolean;
  /** Deletes the corner, on a right-click. */
  onCut: () => void;
}

/** An outline's corner on the map, which a right-click deletes. */
export function CornerDot({
  x,
  z,
  r,
  closes = false,
  onCut,
  ...props
}: CornerDotProps) {
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer; the keys undo a corner
    <circle
      cx={x}
      cy={z}
      r={r * (closes ? 0.7 : 0.5)}
      fill={closes ? "var(--color-focus)" : "var(--color-surface)"}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.15}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onCut();
      }}
      {...props}
    />
  );
}
