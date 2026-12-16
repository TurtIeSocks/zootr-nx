import {
  Circle,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CircleSlash,
  Eye,
  type LucideIcon,
} from "lucide-react";
import type { LookKind } from "@/lib/checks/rows";

/** Each look's icon and colour. Shapes differ as well as colours.
 * Unknown keeps the plain circle the tab had before logic. */
export const LOOKS: Record<LookKind, { icon: LucideIcon; className: string }> =
  {
    done: { icon: CircleCheck, className: "text-primary" },
    in_logic: { icon: CircleDot, className: "text-info-ink" },
    needs: { icon: CircleDashed, className: "text-danger" },
    skipped: { icon: CircleSlash, className: "text-gold-ink" },
    unknown: { icon: Circle, className: "text-control-border" },
  };

/** The eye's icon and colour, beside a known check's look: a check is known
 * whatever its look, so it isn't one of them. */
export const KNOWN = { icon: Eye, className: "text-known-ink" };

/** A look's colour class, for drawing it elsewhere (the map). */
export const lookClass = (look: LookKind) => LOOKS[look].className;
