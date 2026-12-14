import { Fragment, type ReactNode } from "react";
import type { Cell, Placement } from "@/bindings";
import { Tip } from "@/components/tip";
import { TITLES } from "@/lib/items/layout";
import { cn } from "@/lib/utils";

/** Props for {@link SectionGrid}. */
export interface SectionGridProps {
  placement: Placement;
  /** The section's cells, each with where it sits among all the cells. */
  cells: { cell: Cell; at: number }[];
  size: number;
  ink: string;
  /** Draws the section's title above it. */
  heading?: boolean;
  /** Draws one cell. */
  children: (cell: Cell, at: number) => ReactNode;
}

/** A section's title and its cells, `placement.width` to a row. A section
 * laid out in rows starts each with its label (the short name of a
 * dungeon, the full one on hover; the tiles already name it, so screen
 * readers skip it), and keeps its width. */
export function SectionGrid({
  placement,
  cells,
  size,
  ink,
  heading = true,
  children,
}: SectionGridProps) {
  const rows = cells.some(({ cell }) => cell.row);

  return (
    <>
      {heading && (
        <h3
          className={cn(
            "mb-1.5 ml-0.5 font-semibold text-[10.5px] uppercase leading-3.5 tracking-[0.08em] opacity-80",
            ink,
          )}
        >
          {TITLES[placement.section]}
        </h3>
      )}
      {/* As wide as its tiles, so a row's label doesn't take the slack. */}
      <div
        className="grid w-max gap-1"
        style={{
          gridTemplateColumns: `${rows ? "auto " : ""}repeat(${placement.width}, ${size}px)`,
        }}
      >
        {cells.map(({ cell, at }) => (
          // Bottles share a label, so the position is the key.
          <Fragment key={at}>
            {cell.row && (
              <Tip tip={cell.row.name}>
                <span
                  aria-hidden
                  className={cn(
                    "self-center pr-1 font-semibold text-[10.5px] leading-3.5 tracking-[0.04em] opacity-80",
                    ink,
                  )}
                >
                  {cell.row.short}
                </span>
              </Tip>
            )}
            {children(cell, at)}
          </Fragment>
        ))}
      </div>
    </>
  );
}
