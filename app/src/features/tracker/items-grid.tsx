import { TRACKER_COLUMNS } from "@/bindings";
import { DogList } from "@/features/tracker/dog-list";
import { GoalStrip } from "@/features/tracker/goal-strip";
import { GridSection } from "@/features/tracker/grid-section";
import { columnsOf } from "@/lib/items/layout";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** Props for {@link ItemsGrid}. */
export interface ItemsGridProps {
  /** Puts a layout toolbar on each section. The pop out has none. */
  edit?: boolean;
  /** Paints no background: the pop out's window carries it. */
  bare?: boolean;
}

/** The grid from the items store, as both windows draw it. */
export function ItemsGrid({ edit, bare }: ItemsGridProps) {
  const background = useItems((s) => s.options.background);
  const gap = useItems((s) => s.options.gap);

  return (
    <div
      className={cn("inline-flex flex-col p-3", edit && "rounded-lg")}
      style={{ background: bare ? undefined : background, gap }}
    >
      <GoalStrip />
      <DogList />
      <GridColumns edit={edit} />
    </div>
  );
}

/** The grid's columns of sections. */
function GridColumns({ edit }: Pick<ItemsGridProps, "edit">) {
  const sections = useItems((s) => s.options.sections);
  const gap = useItems((s) => s.options.gap);

  // An empty column isn't drawn, so the pop out trims to what's shown.
  const columns = columnsOf(sections, TRACKER_COLUMNS);

  return (
    <div className="inline-flex items-start" style={{ gap }}>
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
