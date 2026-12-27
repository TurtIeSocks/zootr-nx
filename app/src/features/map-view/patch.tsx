import { useLayoutEffect, useMemo, useRef } from "react";
import type { MapLevel, MapShape } from "@/bindings";
import { ringsPath } from "@/features/map-view/rooms-data";
import { thin } from "@/features/map-view/thin";
import { type Laid, useView3d } from "@/features/map-view/view-3d";
import { cn } from "@/lib/utils";

/** Props for {@link Patch}. */
interface PatchProps
  extends Omit<React.SVGProps<SVGElement>, "d" | "color" | "ref"> {
  /** Its outline: a ring round each stretch and each hole. Kept as handed
   * in while it's the same: the 3D map lays each new one out again. */
  rings: MapShape["rings"];
  /** Which floors it lies on, for the 3D map. */
  on: MapLevel;
  color: string;
  fillOpacity: number;
  /** How solid it is under the pointer, where it takes it. */
  lift?: number;
  /** How far the 2D map's outline may stray from `rings`, in m. */
  stray?: number;
  /** How solid its whole layer is, where the 2D map's group says it. */
  layer?: number;
}

/** A stretch of floor, tinted and outlined. The 3D map lays it over the
 * ground, and gives it the pointer's events as the 2D map does. */
export function Patch({ on, layer, ...flat }: PatchProps) {
  const view = useView3d();

  if (!view) return <Flat {...flat} />;

  return <OnGround on={on} layer={layer} {...flat} />;
}

/** It on the 2D map. */
function Flat({
  rings,
  color,
  lift,
  stray,
  className,
  style,
  ...look
}: Omit<PatchProps, "on" | "layer">) {
  // Kept: a field's outlines are tens of thousands of points.
  const d = useMemo(
    () => ringsPath(stray ? thin(rings, stray) : rings),
    [rings, stray],
  );

  return (
    <path
      d={d}
      fill={color}
      fillRule="evenodd"
      stroke={color}
      strokeLinejoin="round"
      className={cn(
        lift !== undefined && "hover:[fill-opacity:var(--lift)]",
        className,
      )}
      style={
        lift === undefined
          ? style
          : ({ ...style, "--lift": lift } as React.CSSProperties)
      }
      {...(look as React.SVGProps<SVGPathElement>)}
    />
  );
}

/** It on the 3D map: nothing but what stands for it, by which a card finds
 * its place. */
function OnGround({
  rings,
  on,
  color,
  fillOpacity,
  lift,
  layer = 1,
  strokeWidth,
  strokeDasharray,
  stroke,
  stray: _,
  fill: _fill,
  ...rest
}: PatchProps) {
  const view = useView3d();

  const el = useRef<SVGGElement>(null);
  const laid = useRef<Laid | null>(null);

  const level = JSON.stringify(on);
  const takes = !!(rest.onClick || rest.onPointerEnter || rest.onPointerDown);

  useLayoutEffect(() => {
    if (!view || !el.current) return;
    const made = view.lay(el.current);
    laid.current = made;
    return () => {
      made.drop();
      laid.current = null;
    };
  }, [view]);

  useLayoutEffect(() => {
    if (view)
      laid.current?.shape({ rings, on: JSON.parse(level) as MapLevel }, takes);
  }, [view, rings, level, takes]);

  // After every draw: a new look costs no more than telling the same.
  useLayoutEffect(() =>
    laid.current?.look({
      color,
      fill: fillOpacity * layer,
      lift: lift === undefined ? undefined : lift * layer,
      line: stroke === "none" ? 0 : Number(strokeWidth ?? 0),
      lineOpacity: layer,
      dashed: strokeDasharray !== undefined,
    }),
  );

  return (
    <g ref={el} {...(rest as React.SVGProps<SVGGElement>)}>
      {/* What a card stands beside, where the pointer came onto it. */}
      <circle r={1} fill="none" />
    </g>
  );
}
