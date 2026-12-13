import {
  Circle,
  CircleCheck,
  CircleDashed,
  CircleDot,
  type LucideIcon,
} from "lucide-react";
import type { CheckStatus } from "@/bindings";
import { kindOf, type StatusKind } from "@/lib/checks/rows";

/** Each status's icon and colour. Shapes differ as well as colours.
 * Unknown keeps the plain circle the tab had before logic. */
export const LOOKS: Record<
  StatusKind,
  { icon: LucideIcon; className: string }
> = {
  done: { icon: CircleCheck, className: "text-primary" },
  in_logic: { icon: CircleDot, className: "text-info-ink" },
  needs: { icon: CircleDashed, className: "text-danger" },
  unknown: { icon: Circle, className: "text-control-border" },
};

/** A status's colour class, for drawing it elsewhere (the map). */
export const statusClass = (status: CheckStatus | StatusKind) =>
  LOOKS[kindOf(status)].className;
