import { Circle, CircleCheck } from "lucide-react";
import type { Stone } from "@/bindings";
import { cellClass } from "@/components/styles";
import type { TrProps } from "@/features/check-info/fold";
import { ReadButton } from "@/features/check-info/read-button";
import { stoneText } from "@/lib/checks/stones";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";

/** One stone's row: where it stands, then "Read it" or its hint. `tr` is
 * what the list puts on each row. */
export function StoneRow({ stone, ...tr }: { stone: Stone } & TrProps) {
  return (
    <RequestProvider>
      <tr
        {...tr}
        className="transition-colors duration-(--duration-fast) hover:bg-surface-hover"
      >
        <td className={cn(cellClass, "w-10 pr-0")}>
          {stone.read ? (
            <CircleCheck className="size-4 text-ap-ink" aria-label="read" />
          ) : (
            <Circle className="size-4 text-control-border" aria-hidden />
          )}
        </td>
        <td className={cellClass}>{stone.map}</td>
        <td className={cellClass}>
          {stone.hint ? (
            <span className="text-ap-ink">{stoneText(stone.hint)}</span>
          ) : (
            <ReadButton stone={stone} />
          )}
        </td>
        <td className={cellClass} />
        <td className={cn(cellClass, "w-12 text-right")}>
          {stone.read && <ReadButton stone={stone} />}
        </td>
      </tr>
    </RequestProvider>
  );
}
