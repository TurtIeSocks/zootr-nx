import { memo, useMemo } from "react";
import type { Area, MapObject } from "@/bindings";
import { useDebugLayer } from "@/features/map-view/debug-layers";
import { markKey } from "@/features/map-view/marks";
import { KIND_COLOR } from "@/features/map-view/object-kind";
import { useObjects } from "@/features/map-view/objects-data";
import { usePanelStore } from "@/features/map-view/panel-store";
import { Placed } from "@/features/map-view/placed";
import { Track } from "@/features/map-view/track";
import { type Level, layerMap, xyz } from "@/lib/map/levels";
import { looped } from "@/lib/map/lines";

/** Props for {@link MapObjects}. */
interface MapObjectsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
}

/** The Objects layer (derive from rooms spec, step 4): what Link
 * interacts with and every enemy spawn, a dot coloured by kind, while its
 * box is on. A dungeon shows its floor's, an area its age's map's. */
export function MapObjects({ area, level, r }: MapObjectsProps) {
  const on = useDebugLayer("mapObjects");

  if (!on || !area) return null;

  const shown = layerMap(area, level);

  if (!shown) return null;

  return <ObjectsDrawn map={shown.map} floor={shown.floor} r={r} />;
}

/** Props for {@link ObjectsDrawn}. */
interface ObjectsDrawnProps {
  map: string;
  /** The dungeon floor shown, none on an area's map. */
  floor: string | null;
  r: number;
}

/** Each object on the floor. Memoized: the map redraws on every pan,
 * which changes none of this. */
const ObjectsDrawn = memo(function ObjectsDrawn({
  map,
  floor,
  r,
}: ObjectsDrawnProps) {
  const objects = useObjects(map);

  // Kept: a zoom redraws the layer with a new `r` and the same objects.
  const shown = useMemo(
    () =>
      objects.status === "ok"
        ? objects.data
            .map((o, i) => ({ ...o, id: String(i) }))
            .filter((o) => floor === null || o.floor === floor)
            // Walls first, under the dots.
            .sort((a, b) => Number(!a.ring) - Number(!b.ring))
        : [],
    [objects, floor],
  );

  return (
    <g data-objects>
      {shown.map((o) => (
        <ObjectMark
          key={o.id}
          map={map}
          id={o.id}
          kind={o.kind}
          at={o.at}
          ring={o.ring}
          climbOnly={o.stops === "climbing"}
          r={r}
        />
      ))}
    </g>
  );
});

/** Props for {@link ObjectMark}. */
interface ObjectMarkProps {
  map: string;
  id: string;
  kind: string;
  at: MapObject["at"];
  /** A wall's outline: x, z points. */
  ring: MapObject["ring"];
  /** A wall that stops only climbing, drawn dashed. */
  climbOnly: boolean;
  r: number;
}

/** One object: a dot, a diamond for an enemy, a wall's outline, its card
 * opening on hover. */
function ObjectMark({
  map,
  id,
  kind,
  at,
  ring,
  climbOnly,
  r,
}: ObjectMarkProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "object", map, id });
  const color = KIND_COLOR[kind] ?? "var(--color-ink-muted)";
  const size = r * 0.35;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-pin={pin}
      data-kind={kind}
      role="button"
      tabIndex={-1}
      aria-label={`${kind} object`}
      className="pointer-events-auto"
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
    >
      {ring ? (
        <Track
          through={ring.map(([px, pz]) => [px ?? 0, at[1] ?? 0, pz ?? 0])}
          draw={looped}
          fill={color}
          fillOpacity={0.25}
          stroke={color}
          strokeWidth={r * 0.08}
          strokeDasharray={climbOnly ? `${r * 0.3} ${r * 0.2}` : undefined}
        />
      ) : (
        <Placed at={xyz({ at })}>
          {kind === "enemy" ? (
            <rect
              x={-size}
              y={-size}
              width={size * 2}
              height={size * 2}
              transform="rotate(45)"
              fill={color}
              stroke="var(--color-ink)"
              strokeWidth={r * 0.06}
            />
          ) : (
            <circle
              r={size}
              fill={color}
              stroke="var(--color-ink)"
              strokeWidth={r * 0.06}
            />
          )}
        </Placed>
      )}
    </g>
  );
}
