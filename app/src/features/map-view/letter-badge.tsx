/** Props for {@link LetterBadge}. */
interface LetterBadgeProps {
  letter: string;
  /** Its middle. */
  x: number;
  y: number;
  r: number;
  color: string;
}

/** The letter of a way to another floor, alike on both. */
export function LetterBadge({ letter, x, y, r, color }: LetterBadgeProps) {
  return (
    <>
      <circle
        cx={x}
        cy={y}
        r={r}
        fill={color}
        stroke="var(--color-surface)"
        strokeWidth={r * 0.2}
      />
      <text
        x={x}
        y={y}
        fontSize={r * 1.33}
        textAnchor="middle"
        dominantBaseline="central"
        fill="var(--color-surface)"
        className="font-bold"
      >
        {letter}
      </text>
    </>
  );
}
