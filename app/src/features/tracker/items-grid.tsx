import { memo, useMemo } from "react";
import { type Cell, type Placement, TRACKER_COLUMNS } from "@/bindings";
import { isLight } from "@/features/tracker/fallback-icons";
import { SectionToolbar } from "@/features/tracker/section-toolbar";
import { SectionGrid, Tile } from "@/features/tracker/tile";
import { useGained } from "@/features/tracker/use-gained";
import {
  columnsOf,
  inSection,
  missingColor,
  PIXELS,
  TITLES,
} from "@/lib/items/layout";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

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
  const { gained, done } = useGained(cell.tier);
  const veil = useItems((s) => missingColor(s.options));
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

/** Props for {@link ItemsGrid}. */
export interface ItemsGridProps {
  /** Puts a layout toolbar on each section. The pop out has none. */
  edit?: boolean;
  /** Paints no background: the pop out's window carries it. */
  bare?: boolean;
}

/** The grid from the items store, as both windows draw it. */
export function ItemsGrid({ edit, bare }: ItemsGridProps) {
  const sections = useItems((s) => s.options.sections);
  const background = useItems((s) => s.options.background);
  const gap = useItems((s) => s.options.gap);
  // An empty column isn't drawn, so the pop out trims to what's shown.
  const columns = columnsOf(sections, TRACKER_COLUMNS);
  return (
    <div
      className={cn("inline-flex items-start p-3", edit && "rounded-lg")}
      style={{ background: bare ? undefined : background, gap }}
    >
      {columns.map(({ n, shown }) => (
        <div key={n} className="flex flex-col" style={{ gap }}>
          {shown.map((placement) => (
            <GridSection
              key={placement.section}
              placement={placement}
              edit={edit}
            />
          ))}
        </div>
      ))}
    </div>
  );
}

/** Props for {@link GridSection}. */
interface GridSectionProps extends ItemsGridProps {
  placement: Placement;
}

/** A section of the tracker, with its layout toolbar while editing. A
 * section's own window draws one of these and nothing else. */
export function GridSection({ placement, edit }: GridSectionProps) {
  const { section } = placement;
  const all = useItems((s) => s.cells);
  const cells = useMemo(() => inSection(all, section), [all, section]);
  const size = useItems((s) => PIXELS[s.options.size]);
  const titles = useItems((s) => s.options.titles);
  const ink = useInk();
  return (
    <section
      aria-label={TITLES[section]}
      className={cn(
        "group relative",
        // An outline takes no room, so the tab matches the pop out.
        edit &&
          "rounded-sm outline-1 outline-transparent outline-dashed outline-offset-4 transition-[outline-color] duration-(--duration-fast) focus-within:outline-line-strong hover:outline-line-strong",
      )}
    >
      {edit && (
        <SectionToolbar
          placement={placement}
          slots={cells.length}
          fixed={cells.some(({ cell }) => cell.row)}
        />
      )}
      <SectionGrid
        placement={placement}
        cells={cells}
        size={size}
        ink={ink}
        heading={titles}
      >
        {(cell) => <TrackerTile cell={cell} size={size} ink={ink} />}
      </SectionGrid>
    </section>
  );
}
