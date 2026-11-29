import {
  Circle,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CircleSlash,
  type LucideIcon,
} from "lucide-react";
import type { Age, CheckStatus, Row } from "@/bindings";
import { statusLabel } from "@/checks/rows";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";

/** Each status's icon and colour. Shapes differ as well as colours.
 * Unknown keeps the plain circle the tab had before logic. */
const LOOKS: Record<CheckStatus, { icon: LucideIcon; className: string }> = {
  done: { icon: CircleCheck, className: "text-primary" },
  in_logic: { icon: CircleDot, className: "text-info-ink" },
  out_of_logic: { icon: CircleDashed, className: "text-danger" },
  never: { icon: CircleSlash, className: "text-ink-faint" },
  unknown: { icon: Circle, className: "text-control-border" },
};

/** Props for {@link StatusIcon}. */
interface StatusIconProps {
  row: Row;
}

/** A check's status as its circle. A ticked check is done whatever logic
 * last said. */
export function StatusIcon({ row }: StatusIconProps) {
  const status = row.checked ? "done" : row.status;
  const { icon: Icon, className } = LOOKS[status];
  const label = statusLabel(status);
  return label ? (
    <Icon className={cn("size-4", className)} aria-label={label} />
  ) : (
    <Icon className={cn("size-4", className)} aria-hidden />
  );
}

/** Props for {@link AgeBadge}. */
interface AgeBadgeProps {
  age: Age | null;
}

/** C or A on a check only one age can get. */
export function AgeBadge({ age }: AgeBadgeProps) {
  if (!age) return null;
  return (
    <Tip tip={`Only ${age.toLowerCase()} Link can get this`} focusable>
      <Badge shape="square">
        <span aria-hidden>{age[0]}</span>
        <span className="sr-only">{age} only</span>
      </Badge>
    </Tip>
  );
}
