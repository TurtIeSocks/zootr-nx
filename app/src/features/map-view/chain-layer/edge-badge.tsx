/** Props for {@link EdgeBadge}. */
interface EdgeBadgeProps {
  x: number;
  z: number;
  /** A pin's radius, which the badge's text is a multiple of. */
  r: number;
  /** The area the chain goes on in. */
  label: string;
  onOpen: () => void;
}

/** A badge on a map's edge naming the area an arrow goes on in. Clicking it
 * goes there, the chain kept. */
export function EdgeBadge({ x, z, r, label, onOpen }: EdgeBadgeProps) {
  const size = r * 1.1;
  const w = (label.length * 0.58 + 1.6) * size;
  const h = size * 1.7;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`Chain goes on in ${label}`}
      className="cursor-pointer"
      onClick={onOpen}
      onKeyDown={(e) => e.key === "Enter" && onOpen()}
    >
      <rect
        x={x - w / 2}
        y={z - h / 2}
        width={w}
        height={h}
        rx={h / 2}
        fill="var(--color-surface)"
        className="stroke-gold"
        strokeWidth={r * 0.15}
      />
      <text
        x={x}
        y={z}
        fontSize={size}
        textAnchor="middle"
        dominantBaseline="central"
        className="fill-ink font-semibold"
      >
        {label}
      </text>
    </g>
  );
}
