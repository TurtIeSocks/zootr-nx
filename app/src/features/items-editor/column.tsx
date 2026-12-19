import type { ReactNode } from "react";
import type { Cell, Intent, ItemsView, Placement, Section } from "@/bindings";
import { SectionGrid } from "@/features/tracker";
import { inSection, unused } from "@/lib/items/layout";
import { EditTile } from "./edit-tile";
import { INK, SIZE } from "./layout";
import { LockedTile } from "./locked-tile";

/** Props for {@link Column}. */
interface ColumnProps {
  view: ItemsView;
  /** The view's cells, numbered so each tile has a name of its own. */
  cells: Cell[];
  placements: Placement[];
  onClick: (at: number, intent: Intent) => void;
  locks: string[];
  header?: (section: Section) => ReactNode;
}

/** Sections stacked top to bottom, their tiles as buttons. */
export function Column({
  view,
  cells,
  placements,
  onClick,
  locks,
  header,
}: ColumnProps) {
  return (
    <div className="flex flex-col gap-5">
      {placements
        .filter((p) => !unused(cells, p.section))
        .map((placement) => (
          <section key={placement.section}>
            {header?.(placement.section)}
            <SectionGrid
              placement={placement}
              cells={inSection(cells, placement.section)}
              size={SIZE}
              ink={INK}
            >
              {(cell, at) => {
                const lock = view.locked[at];
                if (lock != null)
                  return <LockedTile cell={cell} why={locks[lock] ?? ""} />;
                return (
                  <EditTile
                    cell={cell}
                    cap={view.caps[at] ?? null}
                    staged={view.staged[at] ?? false}
                    onClick={(intent) => onClick(at, intent)}
                  />
                );
              }}
            </SectionGrid>
          </section>
        ))}
    </div>
  );
}
