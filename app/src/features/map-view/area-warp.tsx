import { Navigation } from "lucide-react";
import {
  type Area,
  commands,
  type Landing,
  type MapPart,
  type MapShortcut,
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
import { usePanel } from "@/features/map-view/panel-store";
import { partsOf, shortcutsOf } from "@/features/map-view/parts";
import { call } from "@/lib/api";
import { WORLD_SIZE } from "@/lib/map/levels";

/** Props for {@link AreaWarps}. */
interface AreaWarpsProps {
  state: MapState;
  age: 0 | 1;
  /** A pin's radius, which a badge's is a multiple of. */
  r: number;
}

/** Dev mode's warp beside each area's badge on the world map: a menu of
 * its parts, its map at the map's age first, then its shortcuts. */
export function AreaWarps({ state, age, r }: AreaWarpsProps) {
  const warping = usePanel((s) => s.dev.warping);
  const parts = usePanel((s) => s.dev.parts);
  const shortcuts = usePanel((s) => s.dev.shortcuts);
  if (!warping || !parts) return null;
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

/** Props for {@link RoomWarps}. */
interface RoomWarpsProps {
  /** The dungeon shown. */
  area: Area;
  age: 0 | 1;
}

/** Dev mode's list of a dungeon's rooms, over its map's corner, each with
 * its warp, then its shortcuts. */
export function RoomWarps({ area, age }: RoomWarpsProps) {
  const on = usePanel((s) => s.dev.on);
  const warping = usePanel((s) => s.dev.warping);
  const parts = usePanel((s) => s.dev.parts);
  const shortcuts = usePanel((s) => s.dev.shortcuts);
  if (!on || !warping || !parts) return null;
  const mine = partsOf(parts, area, age);
  const quick = shortcutsOf(shortcuts, area);
  if (mine.length === 0 && quick.length === 0) return null;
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
        <PartsMenu
          label={`${area.label} rooms`}
          parts={mine}
          shortcuts={quick}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Props for {@link PartsMenu}. */
interface PartsMenuProps {
  label: string;
  /** Each with a landing, the one to lead with first. */
  parts: MapPart[];
  /** Its warps to a moment of the game, after the parts. */
  shortcuts: MapShortcut[];
}

/** A menu's warps to `parts` under `label`: the first's in line, each
 * other's in its own submenu, then each of `shortcuts`. */
function PartsMenu({ label, parts, shortcuts }: PartsMenuProps) {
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
      <Shortcuts shortcuts={shortcuts} />
    </>
  );
}

/** A menu's warps to a moment of the game, each set up as playing there
 * leaves it. */
function Shortcuts({ shortcuts }: { shortcuts: MapShortcut[] }) {
  const warping = usePanel((s) => s.dev.warping);
  if (shortcuts.length === 0) return null;
  return (
    <>
      <DropdownMenuSeparator />
      <DropdownMenuLabel className="text-ink-muted text-xs">
        Shortcuts
      </DropdownMenuLabel>
      {shortcuts.map((s) => (
        <DropdownMenuItem
          key={s.label}
          onSelect={() =>
            void warping?.run(() => call(commands.devTakeShortcut(s.label)))
          }
        >
          {s.label}
        </DropdownMenuItem>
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
