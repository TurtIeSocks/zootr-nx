import { Navigation } from "lucide-react";
import {
  type Area,
  commands,
  type Landing,
  type MapPart,
  type MapState,
} from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { call } from "@/lib/api";
import { WORLD_SIZE } from "@/map/levels";
import { usePanel } from "@/map/panel-store";
import { partsOf } from "@/map/parts";

/** Props for {@link AreaWarps}. */
interface AreaWarpsProps {
  state: MapState;
  age: 0 | 1;
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
}

/** Dev mode's warp beside each area's badge on the world map: a menu of
 * its parts, its map at the map's age first. */
export function AreaWarps({ state, age, r }: AreaWarpsProps) {
  const warping = usePanel((s) => s.dev.warping);
  const parts = usePanel((s) => s.dev.parts);
  if (!warping || !parts) return null;
  return state.areas.map((a) => {
    if (!a.world) return null;
    const mine = partsOf(parts, a, age);
    if (mine.length === 0) return null;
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
          <PartsMenu label={a.label} parts={mine} />
        </DropdownMenuContent>
      </DropdownMenu>
    );
  });
}

/** Props for {@link RoomWarps}. */
interface RoomWarpsProps {
  /** The dungeon shown. */
  area: Area;
  age: 0 | 1;
}

/** Dev mode's list of a dungeon's rooms, over its map's corner, each with
 * its warp. */
export function RoomWarps({ area, age }: RoomWarpsProps) {
  const on = usePanel((s) => s.dev.on);
  const warping = usePanel((s) => s.dev.warping);
  const parts = usePanel((s) => s.dev.parts);
  if (!on || !warping || !parts) return null;
  const mine = partsOf(parts, area, age);
  if (mine.length === 0) return null;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="icon-sm"
          variant="secondary"
          className="shadow-md"
          aria-label={`Warp to a room of ${area.label}`}
        >
          <Navigation />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        side="right"
        className="max-h-[70vh] overflow-auto"
      >
        <PartsMenu label={`${area.label} rooms`} parts={mine} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Props for {@link PartsMenu}. */
interface PartsMenuProps {
  label: string;
  /** Each with a landing, the one to lead with first. */
  parts: MapPart[];
}

/** A menu's warps to `parts` under `label`: the first's in line, each
 * other's in its own submenu. */
function PartsMenu({ label, parts }: PartsMenuProps) {
  const [first, ...rest] = parts;
  return (
    <>
      <DropdownMenuLabel>{label}</DropdownMenuLabel>
      {first && <Landings part={first} />}
      {rest.length > 0 && <DropdownMenuSeparator />}
      {rest.map((p) => (
        <DropdownMenuSub key={`${p.map}-${p.room}`}>
          <DropdownMenuSubTrigger>{p.label}</DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            <Landings part={p} />
          </DropdownMenuSubContent>
        </DropdownMenuSub>
      ))}
    </>
  );
}

/** A part's "Warp here", to its landing nearest its middle, then its
 * others. */
function Landings({ part }: { part: MapPart }) {
  const warping = usePanel((s) => s.dev.warping);
  const go = (l: Landing) =>
    void warping?.run(() =>
      call(commands.devWarpPart(l.place, l.beside, l.spot)),
    );
  const [first, ...others] = part.landings;
  if (!first) return null;
  return (
    <>
      <DropdownMenuItem onSelect={() => go(first)}>
        Warp here
        <span className="ml-auto text-ink-muted text-xs">{first.label}</span>
      </DropdownMenuItem>
      {others.length > 0 && (
        <>
          <DropdownMenuSeparator />
          <DropdownMenuLabel className="text-ink-muted text-xs">
            {others[0]?.label.startsWith("beside")
              ? "Other placements"
              : first.beside
                ? "Other doors"
                : "Other arrivals"}
          </DropdownMenuLabel>
          {others.map((l) => (
            <DropdownMenuItem
              key={`${l.place}-${l.beside}`}
              onSelect={() => go(l)}
            >
              {l.label}
            </DropdownMenuItem>
          ))}
        </>
      )}
    </>
  );
}
