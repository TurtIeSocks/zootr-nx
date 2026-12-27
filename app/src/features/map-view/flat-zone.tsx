import { useId, useMemo } from "react";
import type { MapShape } from "@/bindings";
import { ringsPath } from "@/features/map-view/rooms-data";
import { cn } from "@/lib/utils";

/** Props for {@link FlatZone}. */
interface FlatZoneProps
  extends Omit<React.SVGProps<SVGGElement>, "color" | "ref"> {
  rings: MapShape["rings"];
  /** Where another floor lies over it. */
  covered: MapShape["rings"];
  color: string;
  fillOpacity: number;
  /** How solid it is under the pointer. */
  lift: number;
  strokeWidth: number;
}

/** Past the edge of every map, all round. */
const ALL = "M-1e5 -1e5H1e5V1e5H-1e5Z";

/** A zone on the 2D map, whose picture shows the highest floor: where that
 * isn't the zone's, its tint is left out and its outline dashed. All of it
 * takes the pointer. */
export function FlatZone({
  rings,
  covered,
  color,
  fillOpacity,
  lift,
  strokeWidth,
  className,
  style,
  ...rest
}: FlatZoneProps) {
  const id = useId();

  const d = useMemo(() => ringsPath(rings), [rings]);
  const over = useMemo(() => ringsPath(covered), [covered]);

  return (
    <g
      className={cn("group/zone", className)}
      style={{ ...style, "--lift": lift } as React.CSSProperties}
      {...rest}
    >
      <path d={d} fill="transparent" fillRule="evenodd" />
      {over && (
        <>
          <clipPath id={`${id}open`}>
            <path d={ALL + over} clipRule="evenodd" />
          </clipPath>
          <clipPath id={`${id}under`}>
            <path d={over} clipRule="evenodd" />
          </clipPath>
        </>
      )}
      <path
        d={d}
        fill={color}
        fillOpacity={fillOpacity}
        fillRule="evenodd"
        stroke={color}
        strokeWidth={strokeWidth}
        strokeLinejoin="round"
        clipPath={over ? `url(#${id}open)` : undefined}
        className="group-hover/zone:[fill-opacity:var(--lift)]"
      />
      {over && (
        <path
          data-covered
          d={d}
          fill="none"
          stroke={color}
          strokeWidth={strokeWidth}
          strokeDasharray={`${strokeWidth * 4} ${strokeWidth * 3}`}
          clipPath={`url(#${id}under)`}
        />
      )}
    </g>
  );
}
