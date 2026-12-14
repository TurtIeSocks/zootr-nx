import type { Row } from "@/bindings";
import { kindOf, statusLabel } from "@/lib/checks/rows";
import { LOOKS } from "@/lib/checks/status-looks";
import { cn } from "@/lib/utils";

/** Props for {@link StatusIcon}. */
interface StatusIconProps {
  row: Row;
}

/** A check's status as its circle. A ticked check is done whatever logic
 * last said. */
export function StatusIcon({ row }: StatusIconProps) {
  const status = row.checked ? "done" : row.status;
  const { icon: Icon, className } = LOOKS[kindOf(status)];
  const label = statusLabel(status);

  return label ? (
    <Icon className={cn("size-4", className)} aria-label={label} />
  ) : (
    <Icon className={cn("size-4", className)} aria-hidden />
  );
}
