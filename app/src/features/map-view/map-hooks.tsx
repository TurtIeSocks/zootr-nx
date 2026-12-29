import { memo, useMemo } from "react";
import type { Area, MapHook, MapLevel, MapShape } from "@/bindings";
import { useDebugLayer } from "@/features/map-view/debug-layers";
import type { Target } from "@/features/map-view/hooks-data";
import { markKey } from "@/features/map-view/marks";
import { KIND_COLOR } from "@/features/map-view/object-kind";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { Patch } from "@/features/map-view/patch";
import { Placed } from "@/features/map-view/placed";
import { Track } from "@/features/map-view/track";
import { useTargets } from "@/features/map-view/use-targets";
import type { Point } from "@/lib/map/levels";
import { type Level, layerMap, xyz } from "@/lib/map/levels";
import { looped } from "@/lib/map/lines";

const COLOR = KIND_COLOR.hookshot ?? "currentColor";
const CHECK = KIND_COLOR.item ?? "currentColor";

/** No floor in reach. */
const NO_RINGS: MapShape["rings"] = [];

/** A level circle of radius `range` round `at`, by points. */
const ringRound = ([x, y, z]: Point, range: number) =>
  Array.from({ length: 72 }, (_, i): Point => {
    const turn = (i / 36) * Math.PI;
    return [x + Math.cos(turn) * range, y, z + Math.sin(turn) * range];
  });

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
 * fainter and outlines both spheres. The checks Link fetches, saved or
 * drafted, show the same way in their own colour. A dungeon shows its
 * floor's, an area its age's map's. */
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
  const targets = useTargets(map);

  return (
    <g data-hooks>
      {targets.map((target) => (
        <HookReach
          key={target.id}
          map={map}
          target={target}
          floor={floor}
          r={r}
        />
      ))}
    </g>
  );
});

/** The floors `hook`'s `weapon` can reach, from its height. */
function within(hook: MapHook, weapon: number): MapLevel {
  const range = hook.reach[weapon]?.range ?? 0;
  const [, y] = xyz(hook);
  return { between: [y - range, y + range] };
}

/** Props for {@link HookReach}. */
interface HookReachProps {
  map: string;
  target: Target;
  floor: string | null;
  r: number;
}

/** One target's floor in reach on the floor shown, and its ring when it
 * stands there too. It subscribes to whether it's hovered. */
function HookReach({ map, target, floor, r }: HookReachProps) {
  const { enter, leave } = usePanelStore().getState();

  const { id, hook, comes } = target;
  const pin = markKey({ kind: "hook", map, id });

  const hovered = usePanel((s) => s.hover === pin);

  const at = xyz(hook);
  const line = r * 0.08;
  const color = comes ? CHECK : COLOR;

  // Kept: the 3D map lays each new outline out again.
  const [near = NO_RINGS, far = NO_RINGS] = useMemo(
    () =>
      hook.reach.map((w) =>
        w.parts.filter((p) => p.floor === floor).flatMap((p) => p.rings),
      ),
    [hook, floor],
  );

  return (
    <g data-hook={hook.name}>
      {hovered && (
        <Patch
          rings={far}
          on={within(hook, 1)}
          color={color}
          fillOpacity={0.15}
          strokeWidth={line}
          strokeDasharray={`${r * 0.3} ${r * 0.2}`}
        />
      )}
      <Patch
        rings={near}
        on={within(hook, 0)}
        color={color}
        fillOpacity={hovered ? 0.35 : 0.1}
        stroke={hovered ? color : "none"}
        strokeWidth={line}
      />
      {hovered &&
        hook.reach.map((w) => (
          <Track
            key={w.weapon}
            through={ringRound(at, w.range ?? 0)}
            draw={looped}
            fill="none"
            stroke={color}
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
          aria-label={comes ? `${hook.name}, fetched` : "hookshot target"}
          className="pointer-events-auto"
          // Not while a drag pans the map.
          onPointerEnter={(e) => !e.buttons && enter(pin)}
          onPointerLeave={leave}
        >
          <Placed at={at}>
            <circle
              r={r * 0.45}
              fill={color}
              fillOpacity={0.3}
              stroke={color}
              strokeWidth={r * 0.15}
            />
          </Placed>
        </g>
      )}
    </g>
  );
}
