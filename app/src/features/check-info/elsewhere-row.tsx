import { Circle, CircleCheck } from "lucide-react";
import type { Elsewhere } from "@/bindings";
import { cellClass } from "@/components/styles";
import type { TrProps } from "@/features/check-info/fold";
import { cn } from "@/lib/utils";

/** One of Link's items in another world: the item, where it is, found or
 * not. */
export function ElsewhereRow({ row, ...tr }: { row: Elsewhere } & TrProps) {
  return (
    <tr
      {...tr}
      className={cn(
        "transition-colors duration-(--duration-fast) hover:bg-surface-hover",
        row.found && "text-ink-faint",
      )}
    >
      <td className={cn(cellClass, "w-10 pr-0")}>
        {row.found ? (
          <CircleCheck className="size-4 text-have-ink" aria-label="found" />
        ) : (
          <Circle className="size-4 text-control-border" aria-hidden />
        )}
      </td>
      <td
        className={cn(
          cellClass,
          row.found && "line-through decoration-line-strong",
        )}
      >
        {row.item}
      </td>
      <td className={cellClass} colSpan={3}>
        {`${row.player}'s world: ${row.location}`}
      </td>
    </tr>
  );
}
