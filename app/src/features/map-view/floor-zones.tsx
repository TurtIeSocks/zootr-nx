import { memo, useId, useMemo } from "react";
import type { Area } from "@/bindings";
import { useFloorZones } from "@/features/map-view/floor-zones-data";
import { markKey } from "@/features/map-view/marks";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { PickedZones } from "@/features/map-view/picked-zones";
import { ringsPath } from "@/features/map-view/rooms-data";
import { stepped, strayAt, thin } from "@/features/map-view/thin";
import { pickZone } from "@/features/map-view/zone-picks";
import { SURFACE_COLOR } from "@/features/map-view/zone-surface";
import { type Level, layerMap } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";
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
 * on. A dungeon shows its floor's zones, an area its age's map's. In dev
 * mode a click picks one, to make a zone of (draw the logic spec, 3). */
export function FloorZones({ area, level, r }: FloorZonesProps) {
  const on = useUi((s) => s.mapFloorZones);

  if (!on || !area) return null;

  const shown = layerMap(area, level);

  if (!shown) return null;

  return (
    <>
      <ZonesDrawn map={shown.map} floor={shown.floor} r={r} />
      <PickedZones map={shown.map} floor={shown.floor} r={r} />
    </>
  );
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

  const stray = strayAt(r);
  const wide = stepped(r);
  // The hatch's lines run down to the left, this far apart each way.
  const apart = wide * 0.4 * Math.SQRT1_2;

  // Kept: a zoom redraws the layer with a new `r` and mostly the same zones.
  const shapes = useMemo(
    () =>
      zones.status === "ok"
        ? zones.data
            .map((z, id) => ({ ...z, id }))
            .filter((z) => floor === null || z.floor === floor)
            .map((z) => ({ ...z, d: ringsPath(thin(z.rings, stray)) }))
            // Lowest first, so a ledge's zone covers the pool under it.
            .sort((a, b) => (a.heights[1] ?? 0) - (b.heights[1] ?? 0))
        : [],
    [zones, floor, stray],
  );

  return (
    // See-through as one, its fills solid: a zone hides the one under it.
    // The outlines' width is the group's, so a zoom redraws no zone.
    <g
      data-floor-zones
      opacity={0.4}
      strokeWidth={wide * 0.06}
      strokeLinejoin="round"
    >
      <defs>
        {/* A gradient and not a pattern: WebKit paints a pattern's tile
         * afresh for each shape it fills, and a floor has hundreds of
         * slivers. */}
        {Object.entries(SURFACE_COLOR).map(([surface, color]) => (
          <linearGradient
            key={surface}
            id={hatchId(hatch, surface)}
            gradientUnits="userSpaceOnUse"
            spreadMethod="repeat"
            x2={apart}
            y2={apart}
          >
            <stop offset={0.15} stopColor="var(--color-ink)" />
            <stop offset={0.15} stopColor={color} />
          </linearGradient>
        ))}
      </defs>
      {shapes.map((s) => (
        <ZonePath
          key={s.id}
          map={map}
          id={s.id}
          room={s.room}
          floor={s.floor}
          d={s.d}
          surface={s.surface}
          hatch={s.small ? hatchId(hatch, s.surface) : null}
        />
      ))}
    </g>
  );
});

/** The id of `surface`'s hatch, in the layer whose own is `layer`. */
const hatchId = (layer: string, surface: string) =>
  `${layer}${surface.replaceAll(" ", "-")}`;

/** Props for {@link ZonePath}. */
interface ZonePathProps {
  map: string;
  /** Its place in the map's list. */
  id: number;
  /** The game's room number, and the dungeon floor it draws on. */
  room: number | null;
  floor: string | null;
  d: string;
  surface: string;
  /** Its surface's hatch's id, for a small zone. */
  hatch: string | null;
}

/** One zone, its card opening on hover, and in dev mode picked by a click,
 * or dropped. Subscribes to dev mode and whether it's picked. Memoized: a
 * floor has hundreds, and a zoom changes none of them. */
const ZonePath = memo(function ZonePath({
  map,
  id,
  room,
  floor,
  d,
  surface,
  hatch,
}: ZonePathProps) {
  const picked = useShell(
    (s) => s.pages?.picks?.map === map && s.pages.picks.ids.includes(id),
  );

  const store = usePanelStore();
  const dev = usePanel((s) => s.dev.on && !s.bare);

  const { enter, leave } = store.getState();
  const pin = markKey({ kind: "zone", map, id: String(id) });
  const color = SURFACE_COLOR[surface] ?? "var(--color-ink-muted)";
  const pick = () =>
    pickZone(store.getState(), { map, id, room, floor }).catch((e) =>
      toast.error(e),
    );

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <path
      data-pin={pin}
      data-surface={surface}
      role="button"
      tabIndex={-1}
      aria-label={`${surface} zone`}
      aria-pressed={dev ? picked : undefined}
      className={cn("pointer-events-auto", dev && "cursor-pointer")}
      onClick={dev ? pick : undefined}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
      d={d}
      fill={hatch ? `url(#${hatch}) ${color}` : color}
      fillRule="evenodd"
      stroke={color}
    />
  );
});
