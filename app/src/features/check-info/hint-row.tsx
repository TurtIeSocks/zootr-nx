import { Circle, CircleCheck } from "lucide-react";
import type { HintSource } from "@/bindings";
import { cellClass } from "@/components/styles";
import type { TrProps } from "@/features/check-info/fold";
import { ReadButton } from "@/features/check-info/read-button";
import { SaidLines } from "@/features/check-info/said-lines";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";

/** One hint's row: who tells it (a stone, only where it stands), then
 * "Read it" or what it says. `tr` is what the list puts on each row. */
export function HintRow({ hint, ...tr }: { hint: HintSource } & TrProps) {
  return (
    <RequestProvider>
      <tr
        {...tr}
        className="transition-colors duration-(--duration-fast) hover:bg-surface-hover"
      >
        <td className={cn(cellClass, "w-10 pr-0")}>
          {hint.read ? (
            <CircleCheck className="size-4 text-ap-ink" aria-label="read" />
          ) : (
            <Circle className="size-4 text-control-border" aria-hidden />
          )}
        </td>
        <td className={cellClass}>
          {hint.kind === "stone" ? (
            hint.map
          ) : (
            <>
              {hint.title}
              <p className="text-ink-muted text-xs">{hint.map}</p>
            </>
          )}
        </td>
        <td className={cellClass}>
          {hint.says ? (
            <SaidLines says={hint.says} className="text-ap-ink" />
          ) : (
            <ReadButton hint={hint} />
          )}
        </td>
        <td className={cellClass} />
        <td className={cn(cellClass, "w-12 text-right")}>
          {hint.read && <ReadButton hint={hint} />}
        </td>
      </tr>
    </RequestProvider>
  );
}
