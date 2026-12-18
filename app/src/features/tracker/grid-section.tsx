import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  EyeOff,
  type LucideIcon,
} from "lucide-react";
import { memo, useMemo } from "react";
import type { Cell, Placement } from "@/bindings";
import { Divider } from "@/features/tracker/divider";
import { isLight } from "@/features/tracker/fallback-icons";
import { MoveButton } from "@/features/tracker/move-button";
import { PopOutButton } from "@/features/tracker/pop-out-button";
import { SectionGrid } from "@/features/tracker/section-grid";
import { Tile } from "@/features/tracker/tile";
import { useGained } from "@/features/tracker/use-gained";
import { WidthSteps } from "@/features/tracker/width-steps";
import {
  inSection,
  type Move,
  missingColor,
  PIXELS,
  TITLES,
  unused,
} from "@/lib/items/layout";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** The four arrows, in the toolbar's order. `{}` is the section's title. */
const ARROWS: [Move, LucideIcon, string][] = [
  ["left", ChevronLeft, "Move {} left"],
  ["up", ChevronUp, "Move {} up"],
  ["down", ChevronDown, "Move {} down"],
  ["right", ChevronRight, "Move {} right"],
];

/** Props for {@link GridSection}. */
interface GridSectionProps {
  placement: Placement;
  /** Puts a layout toolbar on the section. The pop out has none. */
  edit?: boolean;
}

/** A section of the tracker, with its layout toolbar while editing. A
 * section's own window draws one of these and nothing else. The toolbar
 * floats above the section, shown on hover or focus, so the preview
 * matches the pop out at rest. */
export function GridSection({ placement, edit }: GridSectionProps) {
  const { section } = placement;

  const none = useItems((s) => unused(s.cells, section));

  const title = TITLES[section];

  if (none) return null;

  return (
    <section
      aria-label={title}
      className={cn(
        "group relative",
        // An outline takes no room, so the tab matches the pop out.
        edit &&
          "rounded-sm outline-1 outline-transparent outline-dashed outline-offset-4 transition-[outline-color] duration-(--duration-fast) focus-within:outline-line-strong hover:outline-line-strong",
      )}
    >
      {edit && (
        <div
          role="toolbar"
          aria-label={`${title} layout`}
          className="absolute bottom-full left-0 z-10 mb-1.5 flex items-center gap-0.5 whitespace-nowrap rounded-sm border border-line bg-surface-raised p-0.5 text-ink opacity-0 shadow-md transition-opacity duration-(--duration-fast) focus-within:opacity-100 group-hover:opacity-100"
        >
          {ARROWS.map(([m, icon, label]) => (
            <MoveButton
              key={m}
              section={section}
              move={m}
              icon={icon}
              label={label}
            />
          ))}
          <Divider />
          <WidthSteps placement={placement} />
          <MoveButton
            section={section}
            move="hide"
            icon={EyeOff}
            label="Hide {}"
          />
          <Divider />
          <PopOutButton section={section} />
        </div>
      )}
      <SectionTiles placement={placement} />
    </section>
  );
}

/** The section's title and its tiles. Subscribes to the cells and the
 * options that size and ink them. */
function SectionTiles({ placement }: { placement: Placement }) {
  const all = useItems((s) => s.cells);
  const size = useItems((s) => PIXELS[s.options.size]);
  const titles = useItems((s) => s.options.titles);

  const ink = useInk();

  const { section } = placement;

  const cells = useMemo(() => inSection(all, section), [all, section]);

  return (
    <SectionGrid
      placement={placement}
      cells={cells}
      size={size}
      ink={ink}
      heading={titles}
    >
      {(cell) => <TrackerTile cell={cell} size={size} ink={ink} />}
    </SectionGrid>
  );
}

/** Ink for what's drawn straight on the tracker's background: dark on a
 * light one, white on a dark one, whichever contrasts more. */
function useInk() {
  const light = useItems((s) => isLight(s.options.background));

  return light ? "text-neutral-900" : "text-white";
}

/** Props for {@link TrackerTile}. */
interface TrackerTileProps {
  cell: Cell;
  size: number;
  ink: string;
}

/** A tile that flashes when its tier goes up. Memoized: the store keeps
 * the cells a state didn't change, so only the changed tiles redraw. */
const TrackerTile = memo(function TrackerTile({
  cell,
  size,
  ink,
}: TrackerTileProps) {
  const veil = useItems((s) => missingColor(s.options));

  const { gained, done } = useGained(cell.tier);

  return (
    <Tile
      cell={cell}
      size={size}
      ink={ink}
      veil={veil}
      className={cn(gained && "animate-gain")}
      onAnimationEnd={done}
    />
  );
});
