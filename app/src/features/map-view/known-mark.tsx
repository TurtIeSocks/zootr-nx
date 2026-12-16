import { KNOWN } from "@/lib/checks/status-looks";

/** Props for {@link KnownMark}. */
interface KnownMarkProps {
  /** The middle and radius of the badge it rides on. */
  x: number;
  z: number;
  r: number;
}

/** The Checks tab's eye on a small disc, over the top left of a badge:
 * Link saw an item there he hasn't got. A pin is too small for an eye to
 * read on, so it wears a ring instead. */
export function KnownMark({ x, z, r }: KnownMarkProps) {
  const [cx, cz, cr] = [x - r * 0.78, z - r * 0.78, r * 0.52];
  const size = cr * 1.5;

  return (
    <g data-known className={KNOWN.className} pointerEvents="none">
      <circle
        cx={cx}
        cy={cz}
        r={cr}
        fill="currentColor"
        stroke="var(--color-surface)"
        strokeWidth={cr * 0.25}
      />
      <KNOWN.icon
        x={cx - size / 2}
        y={cz - size / 2}
        width={size}
        height={size}
        color="var(--color-surface)"
        strokeWidth={2.5}
        aria-hidden
      />
    </g>
  );
}
