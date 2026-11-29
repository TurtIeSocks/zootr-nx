import {
  Circle,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CircleSlash,
  type LucideIcon,
} from "lucide-react";
import type { CheckStatus } from "@/bindings";

/** Each status's icon and colour. Shapes differ as well as colours.
 * Unknown keeps the plain circle the tab had before logic. */
export const LOOKS: Record<
  CheckStatus,
  { icon: LucideIcon; className: string }
> = {
  done: { icon: CircleCheck, className: "text-primary" },
  in_logic: { icon: CircleDot, className: "text-info-ink" },
  out_of_logic: { icon: CircleDashed, className: "text-danger" },
  never: { icon: CircleSlash, className: "text-ink-faint" },
  unknown: { icon: Circle, className: "text-control-border" },
};

/** A status's colour class, for drawing it elsewhere (the map). */
export const statusClass = (status: CheckStatus) => LOOKS[status].className;
