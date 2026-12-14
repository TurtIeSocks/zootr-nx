import type { MapState } from "@/bindings";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { usePanel } from "@/features/map-view/panel-store";
import { partsOf, shortcutsOf } from "@/features/map-view/parts";
import { PartsMenu } from "@/features/map-view/parts-menu";
import { WORLD_SIZE } from "@/lib/map/levels";

/** Props for {@link AreaWarps}. */
interface AreaWarpsProps {
  state: MapState;
  age: 0 | 1;
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
}

/** Dev mode's warp beside each area's badge on the world map: a menu of
 * its parts, its map at the map's age first, then its shortcuts. Nothing
 * out of dev mode. */
export function AreaWarps({ state, age, r }: AreaWarpsProps) {
  const dev = usePanel((s) => s.dev.on);
  const warping = usePanel((s) => s.dev.warping);
  const parts = usePanel((s) => s.dev.parts);
  const shortcuts = usePanel((s) => s.dev.shortcuts);

  if (!dev || !warping || !parts) return null;

  return state.areas.map((a) => {
    if (!a.world) return null;
    const mine = partsOf(parts, a, age);
    const quick = shortcutsOf(shortcuts, a);
    if (mine.length === 0 && quick.length === 0) return null;
    const [u, v] = a.world;
    // On the badge's rim, up and right: the badge is r * 1.6 round.
    const x = (u ?? 0) * WORLD_SIZE[0] + r * 1.2;
    const z = (v ?? 0) * WORLD_SIZE[1] - r * 1.2;
    return (
      <DropdownMenu key={a.name}>
        <DropdownMenuTrigger asChild>
          {/* biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element */}
          <g
            role="button"
            tabIndex={0}
            aria-label={`Warp to ${a.label}`}
            className="cursor-pointer"
            onPointerDown={(e) => e.stopPropagation()}
          >
            <circle
              cx={x}
              cy={z}
              r={r * 0.7}
              fill="var(--color-ink)"
              stroke="var(--color-surface)"
              strokeWidth={r * 0.15}
            />
            <path
              d={`M ${x} ${z - r * 0.4} L ${x + r * 0.3} ${z + r * 0.35} L ${x} ${z + r * 0.2} L ${x - r * 0.3} ${z + r * 0.35} Z`}
              fill="var(--color-surface)"
            />
          </g>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start">
          <PartsMenu label={a.label} parts={mine} shortcuts={quick} />
        </DropdownMenuContent>
      </DropdownMenu>
    );
  });
}
