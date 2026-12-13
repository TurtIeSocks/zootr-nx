import { Badge } from "@/components/ui/badge";
import type { AreaHint } from "@/lib/checks/stones";
import { cn } from "@/lib/utils";

/** The read stones' hints at an area, on its heading. */
export function AreaPills({ hints }: { hints: AreaHint[] }) {
  return hints.map((h, i) => (
    <Badge
      // biome-ignore lint/suspicious/noArrayIndexKey: two spots may hold one item
      key={`${h.item} ${i}`}
      variant="ap"
      className={cn(h.done && "line-through")}
      aria-label={h.done ? `Hinted: ${h.item}, found` : undefined}
    >
      Hinted: {h.item}
    </Badge>
  ));
}
