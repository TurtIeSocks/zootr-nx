import type { Box } from "@/lib/map/levels";

/** Props for {@link Marquee}. */
interface MarqueeProps {
  box: Box;
  r: number;
}

/** The box a shift drag draws, over every layer. */
export function Marquee({ box, r }: MarqueeProps) {
  return (
    <rect
      data-marquee
      x={box[0]}
      y={box[1]}
      width={box[2]}
      height={box[3]}
      fill="var(--color-focus)"
      fillOpacity={0.12}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.1}
      strokeDasharray={`${r * 0.4} ${r * 0.25}`}
      className="pointer-events-none"
    />
  );
}
