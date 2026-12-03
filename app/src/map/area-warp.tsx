import { commands, type MapState } from "@/bindings";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { call } from "@/lib/api";
import { useGameOptions } from "@/lib/game-options";
import { arrivalsIn, spotOf } from "@/map/arrivals";
import { useDevView } from "@/map/dev-view";
import { WORLD_SIZE } from "@/map/levels";

/** Props for {@link AreaWarps}. */
interface AreaWarpsProps {
  state: MapState;
  age: 0 | 1;
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
}

/** Dev mode's warp beside each area's badge on the world map: a menu
 * leading with "Warp here", to the area's first arrival at the map's
 * age, then every other arrival. */
export function AreaWarps({ state, age, r }: AreaWarpsProps) {
  const options = useGameOptions();
  const { warping } = useDevView();
  if (options.status !== "ok" || !warping) return null;
  const go = (place: string) =>
    void warping.run(() => call(commands.devTeleport(place)));
  return state.areas.map((a) => {
    if (!a.world) return null;
    const [first, ...others] = arrivalsIn(options.data.places, a, age);
    if (!first) return null;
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
          <DropdownMenuLabel>{a.label}</DropdownMenuLabel>
          <DropdownMenuItem onSelect={() => go(first)}>
            Warp here
            <span className="ml-auto text-ink-muted text-xs">
              {spotOf(first)}
            </span>
          </DropdownMenuItem>
          {others.length > 0 && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuLabel className="text-ink-muted text-xs">
                Other arrivals
              </DropdownMenuLabel>
              {others.map((p) => (
                <DropdownMenuItem key={p} onSelect={() => go(p)}>
                  {spotOf(p)}
                  {p.slice(0, p.indexOf("/")) !== a.maps[age] && (
                    <span className="ml-auto text-ink-muted text-xs">
                      {p.slice(0, p.indexOf("/"))}
                    </span>
                  )}
                </DropdownMenuItem>
              ))}
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    );
  });
}
