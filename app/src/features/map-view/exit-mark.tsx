import { Facing } from "@/features/map-view/facing";

/** Props for {@link ExitMark}. */
interface ExitMarkProps {
  r: number;
  /** Which way is out, in radians from +x toward +z. */
  out: number;
  /** The area it leads to. */
  label: string;
  onOpen: () => void;
}

/** A way into a neighbouring area, drawn round 0,0: an arrow pointing out, named. */
export function ExitMark({ r, out, label, onOpen }: ExitMarkProps) {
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
        r={r}
        fill="var(--color-surface)"
        stroke="var(--color-line-strong)"
        strokeWidth={r * 0.12}
      />
      <Facing way={out}>
        <path
          d={`M ${-r * 0.25} ${-r * 0.45} L ${r * 0.35} 0 L ${-r * 0.25} ${r * 0.45}`}
          fill="none"
          stroke="var(--color-ink)"
          strokeWidth={r * 0.18}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </Facing>
      <text
        x={right ? r * 1.4 : -r * 1.4}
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
