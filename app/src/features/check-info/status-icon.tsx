import type { Row } from "@/bindings";
import { lookOf, standingLabel } from "@/lib/checks/rows";
import { LOOKS } from "@/lib/checks/status-looks";
import { cn } from "@/lib/utils";

/** Props for {@link StatusIcon}. */
interface StatusIconProps {
  row: Row;
}

/** A check's standing as its circle. */
export function StatusIcon({ row }: StatusIconProps) {
  const { icon: Icon, className } = LOOKS[lookOf(row)];
  const label = standingLabel(row);

  return label ? (
    <Icon className={cn("size-4", className)} aria-label={label} />
  ) : (
    <Icon className={cn("size-4", className)} aria-hidden />
  );
}
