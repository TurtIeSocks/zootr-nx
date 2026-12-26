import { memo } from "react";
import type { Area, MapHook } from "@/bindings";
import { useDebugLayer } from "@/features/map-view/debug-layers";
import { useHooks } from "@/features/map-view/hooks-data";
import { markKey } from "@/features/map-view/marks";
import { KIND_COLOR } from "@/features/map-view/object-kind";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { ringsPath } from "@/features/map-view/rooms-data";
import { type Level, layerMap } from "@/lib/map/levels";

const COLOR = KIND_COLOR.hookshot;

/** Props for {@link MapHooks}. */
interface MapHooksProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  r: number;
}

/** The Hookshot reach layer (derive from rooms spec, step 6): each
 * hookshot target as a ring over the floor Link can fire the Hookshot at
 * it from, faint. Hovering a target fills that floor, adds the Longshot's
 * fainter and outlines both spheres. A dungeon shows its floor's, an area
 * its age's map's. */
export function MapHooks({ area, level, r }: MapHooksProps) {
  const on = useDebugLayer("mapHooks");

  if (!on || !area) return null;

  const shown = layerMap(area, level);

  if (!shown) return null;

  return <HooksDrawn map={shown.map} floor={shown.floor} r={r} />;
}

/** Props for {@link HooksDrawn}. */
interface HooksDrawnProps {
  map: string;
  /** The dungeon floor shown, none on an area's map. */
  floor: string | null;
  r: number;
}

/** Each target and its reach. Memoized: the map redraws on every pan,
 * which changes none of this. */
const HooksDrawn = memo(function HooksDrawn({
  map,
  floor,
  r,
}: HooksDrawnProps) {
  const hooks = useHooks(map);

  return (
    <g data-hooks>
      {hooks.status === "ok" &&
        hooks.data.map((h, i) => (
          <HookReach
            // biome-ignore lint/suspicious/noArrayIndexKey: the list is the map's, read once and never reordered
            key={i}
            map={map}
            id={String(i)}
            hook={h}
            floor={floor}
            r={r}
          />
        ))}
    </g>
  );
});

/** Props for {@link HookReach}. */
interface HookReachProps {
  map: string;
  id: string;
  hook: MapHook;
  floor: string | null;
  r: number;
}

/** One target's floor in reach on the floor shown, and its ring when it
 * stands there too. It subscribes to whether it's hovered. */
function HookReach({ map, id, hook, floor, r }: HookReachProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "hook", map, id });

  const hovered = usePanel((s) => s.hover === pin);

  const [x = 0, , z = 0] = hook.at.map((v) => v ?? 0);
  const path = (weapon: number) =>
    (hook.reach[weapon]?.parts ?? [])
      .filter((p) => p.floor === floor)
      .map((p) => ringsPath(p.rings))
      .join("");
  const line = r * 0.08;

  return (
    <g data-hook={hook.name}>
      {hovered && (
        <path
          d={path(1)}
          fill={COLOR}
          fillOpacity={0.15}
          fillRule="evenodd"
          stroke={COLOR}
          strokeWidth={line}
          strokeDasharray={`${r * 0.3} ${r * 0.2}`}
        />
      )}
      <path
        d={path(0)}
        fill={COLOR}
        fillOpacity={hovered ? 0.35 : 0.1}
        fillRule="evenodd"
        stroke={hovered ? COLOR : "none"}
        strokeWidth={line}
      />
      {hovered &&
        hook.reach.map((w) => (
          <circle
            key={w.weapon}
            cx={x}
            cy={z}
            r={w.range ?? 0}
            fill="none"
            stroke={COLOR}
            strokeWidth={line}
            strokeDasharray={`${r * 0.1} ${r * 0.2}`}
          />
        ))}
      {hook.floor === floor && (
        // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
        <g
          data-pin={pin}
          role="button"
          tabIndex={-1}
          aria-label="hookshot target"
          className="pointer-events-auto"
          // Not while a drag pans the map.
          onPointerEnter={(e) => !e.buttons && enter(pin)}
          onPointerLeave={leave}
        >
          <circle
            cx={x}
            cy={z}
            r={r * 0.45}
            fill={COLOR}
            fillOpacity={0.3}
            stroke={COLOR}
            strokeWidth={r * 0.15}
          />
        </g>
      )}
    </g>
  );
}
