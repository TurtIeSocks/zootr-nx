import type { CheckKind } from "@/bindings";
import { KINDS } from "@/lib/map/check-kinds";

/** `kind`'s icon, `size` wide, centred on `(x, y)` of the SVG it's in. */
export function KindIcon({
  kind,
  x,
  y,
  size,
}: {
  kind: CheckKind;
  x: number;
  y: number;
  size: number;
}) {
  return (
    <svg
      x={x - size / 2}
      y={y - size / 2}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden
      pointerEvents="none"
    >
      {KINDS[kind].icon}
    </svg>
  );
}
