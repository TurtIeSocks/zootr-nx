import { memo, useId, useMemo } from "react";
import type { Area } from "@/bindings";
import { useFloorZones } from "@/features/map-view/floor-zones-data";
import { markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { ringsPath } from "@/features/map-view/rooms-data";
import { SURFACE_COLOR } from "@/features/map-view/zone-surface";
import { isDungeon, type Level } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link FloorZones}. */
interface FloorZonesProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
}

/** The Floor zones (game) layer (derive from rooms spec, step 3): each
 * room's floor cut by surface, filled by its surface, while its box is
 * on. A dungeon shows its floor's zones, an area its age's map's. */
export function FloorZones({ area, level, r }: FloorZonesProps) {
  const on = useUi((s) => s.mapFloorZones);

  if (!on || !area) return null;

  const dungeon = isDungeon(area);
  const map = dungeon ? area.maps[0] : area.maps[level.age];

  if (!map || (dungeon && !level.floor)) return null;

  return <ZonesDrawn map={map} floor={dungeon ? level.floor : null} r={r} />;
}

/** Props for {@link ZonesDrawn}. */
interface ZonesDrawnProps {
  map: string;
  /** The dungeon floor shown, none on an area's map. */
  floor: string | null;
  r: number;
}

/** Each zone on the floor, filled, outlined, and hatched when small.
 * Memoized: the map redraws on every pan, which changes none of this. */
const ZonesDrawn = memo(function ZonesDrawn({
  map,
  floor,
  r,
}: ZonesDrawnProps) {
  const zones = useFloorZones(map);
  const hatch = useId();

  // Kept: a zoom redraws the layer with a new `r` and the same zones.
  const shapes = useMemo(
    () =>
      zones.status === "ok"
        ? zones.data
            .map((z, i) => ({ ...z, id: String(i), d: ringsPath(z.rings) }))
            .filter((z) => floor === null || z.floor === floor)
            // Lowest first, so a ledge's zone covers the pool under it.
            .sort((a, b) => (a.heights[1] ?? 0) - (b.heights[1] ?? 0))
        : [],
    [zones, floor],
  );

  return (
    // See-through as one, its fills solid: a zone hides the one under it.
    <g data-floor-zones opacity={0.4}>
      <defs>
        <pattern
          id={hatch}
          patternUnits="userSpaceOnUse"
          width={r * 0.4}
          height={r * 0.4}
          patternTransform="rotate(45)"
        >
          <line
            x1={0}
            y1={0}
            x2={0}
            y2={r * 0.4}
            stroke="var(--color-ink)"
            strokeWidth={r * 0.12}
          />
        </pattern>
      </defs>
      {shapes.map((s) => (
        <ZonePath
          key={s.id}
          map={map}
          id={s.id}
          d={s.d}
          surface={s.surface}
          hatch={s.small ? hatch : null}
          r={r}
        />
      ))}
    </g>
  );
});

/** Props for {@link ZonePath}. */
interface ZonePathProps {
  map: string;
  id: string;
  d: string;
  surface: string;
  /** The hatch pattern's id, for a small zone. */
  hatch: string | null;
  r: number;
}

/** One zone, its card opening on hover. */
function ZonePath({ map, id, d, surface, hatch, r }: ZonePathProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "zone", map, id });
  const color = SURFACE_COLOR[surface] ?? "var(--color-ink-muted)";

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-pin={pin}
      data-surface={surface}
      role="button"
      tabIndex={-1}
      aria-label={`${surface} zone`}
      className="pointer-events-auto"
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
    >
      <path
        d={d}
        fill={color}
        fillRule="evenodd"
        stroke={color}
        strokeWidth={r * 0.06}
        strokeLinejoin="round"
      />
      {hatch && <path d={d} fill={`url(#${hatch})`} fillRule="evenodd" />}
    </g>
  );
}
