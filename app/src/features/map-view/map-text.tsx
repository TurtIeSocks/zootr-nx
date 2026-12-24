/** Props for {@link MapText}. */
interface MapTextProps {
  x: number;
  z: number;
  r: number;
  fill: string;
  children: React.ReactNode;
}

/** A name on the map, centred on its point, edged so it reads over any
 * floor. */
export function MapText({ x, z, r, fill, children }: MapTextProps) {
  return (
    <text
      x={x}
      y={z}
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
