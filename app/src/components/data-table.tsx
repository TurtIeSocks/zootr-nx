import type { ReactNode } from "react";
import { tableClass } from "@/components/styles";
import { cn } from "@/lib/utils";

/** The first column's inset, matching the padding of what it sits in. */
const INSET = {
  4: { head: "[&>th]:first:pl-4", body: "[&_td]:first:pl-4" },
  5: { head: "[&>th]:first:pl-5", body: "[&_td]:first:pl-5" },
};

/** Props for {@link DataTable}. */
interface DataTableProps {
  /** The header cells. */
  head: ReactNode;
  /** The first column's inset, in spacing steps. */
  inset: keyof typeof INSET;
  /** Classes for the header, such as pinning it. */
  headClassName?: string;
  /** Classes for the body. */
  bodyClassName?: string;
  /** The rows. */
  children: ReactNode;
}

/** A table of rows under a faint header, a rule under each. */
export function DataTable({
  head,
  inset,
  headClassName,
  bodyClassName,
  children,
}: DataTableProps) {
  return (
    <table className={tableClass}>
      <thead className={cn("text-left text-ink-faint text-xs", headClassName)}>
        <tr
          className={cn(
            "[&>th]:border-line [&>th]:border-b [&>th]:px-3 [&>th]:py-2 [&>th]:font-medium",
            INSET[inset].head,
          )}
        >
          {head}
        </tr>
      </thead>
      <tbody
        className={cn(
          "[&_td]:h-8.5 [&_td]:border-line [&_td]:border-b [&_td]:px-3",
          INSET[inset].body,
          bodyClassName,
        )}
      >
        {children}
      </tbody>
    </table>
  );
}
