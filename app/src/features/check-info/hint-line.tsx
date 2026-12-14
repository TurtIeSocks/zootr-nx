import type { Row } from "@/bindings";
import { hintText } from "@/lib/checks/rows";
import { cn } from "@/lib/utils";

/** Props for {@link HintLine}. */
interface HintLineProps {
  row: Row;
  className?: string;
}

/** The room's hint at a check, in words, while it has one. */
export function HintLine({ row, className }: HintLineProps) {
  if (!row.hint) return null;

  return (
    <p className={cn("text-ap-ink text-xs", className)}>{hintText(row.hint)}</p>
  );
}
