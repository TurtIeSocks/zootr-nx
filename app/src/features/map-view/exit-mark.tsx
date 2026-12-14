/** Props for {@link ExitMark}. */
interface ExitMarkProps {
  x: number;
  z: number;
  r: number;
  /** Which way is out, in radians from +x toward +z. */
  out: number;
  /** The area it leads to. */
  label: string;
  onOpen: () => void;
}

/** A way into a neighbouring area: an arrow pointing out, named. */
export function ExitMark({ x, z, r, out, label, onOpen }: ExitMarkProps) {
  // The name sits on the map's side of the arrow, where it isn't cut off.
  const right = Math.cos(out) < 0;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`To ${label}`}
      className="cursor-pointer"
      onClick={onOpen}
      onKeyDown={(e) => e.key === "Enter" && onOpen()}
    >
      <circle
        cx={x}
        cy={z}
        r={r}
        fill="var(--color-surface)"
        stroke="var(--color-line-strong)"
        strokeWidth={r * 0.12}
      />
      <path
        d={`M ${x - r * 0.25} ${z - r * 0.45} L ${x + r * 0.35} ${z} L ${x - r * 0.25} ${z + r * 0.45}`}
        transform={`rotate(${(out * 180) / Math.PI} ${x} ${z})`}
        fill="none"
        stroke="var(--color-ink)"
        strokeWidth={r * 0.18}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <text
        x={right ? x + r * 1.4 : x - r * 1.4}
        y={z}
        fontSize={r * 0.95}
        textAnchor={right ? "start" : "end"}
        dominantBaseline="central"
        stroke="var(--color-surface)"
        strokeWidth={r * 0.35}
        paintOrder="stroke"
        className="fill-ink font-medium"
      >
        {label}
      </text>
    </g>
  );
}
