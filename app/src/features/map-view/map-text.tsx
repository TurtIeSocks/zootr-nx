/** Props for {@link MapText}. */
interface MapTextProps {
  r: number;
  fill: string;
  children: React.ReactNode;
}

/** A name on the map, centred on 0,0, edged so it reads over any
 * floor. */
export function MapText({ r, fill, children }: MapTextProps) {
  return (
    <text
      fontSize={r * 0.9}
      textAnchor="middle"
      dominantBaseline="central"
      stroke="var(--color-surface)"
      strokeWidth={r * 0.3}
      paintOrder="stroke"
      fill={fill}
      className="font-semibold"
    >
      {children}
    </text>
  );
}
