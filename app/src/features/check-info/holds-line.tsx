import type { Row } from "@/bindings";
import { heldText } from "@/lib/checks/hints";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";

/** Props for {@link HoldsLine}. */
interface HoldsLineProps {
  row: Row;
  className?: string;
}

/** What a check holds, where a hint Link heard names the check, until he
 * has it. It subscribes to that check's item. */
export function HoldsLine({ row, className }: HoldsLineProps) {
  const item = useChecks((s) => s.held[row.spot.hash]);

  if (!item || row.checked) return null;

  return (
    <p className={cn("text-ap-ink text-xs", className)}>{heldText(item)}</p>
  );
}
