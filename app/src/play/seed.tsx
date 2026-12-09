import {
  FlaskConical,
  Globe,
  type LucideIcon,
  Pin,
  TriangleAlert,
} from "lucide-react";
import type { Summary } from "@/bindings";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";

/** Props for {@link ExtrasBadges}. */
interface SeedProps {
  entry: Summary;
}

/** Props for {@link TipBadge}. */
interface TipBadgeProps {
  icon: LucideIcon;
  label: string;
  tip: string;
  variant?: "info" | "ap";
}

/** A small badge that says more on hover. */
function TipBadge({ icon: Icon, label, tip, variant = "info" }: TipBadgeProps) {
  return (
    <Tip focusable tip={tip}>
      <Badge variant={variant}>
        <Icon />
        {label}
      </Badge>
    </Tip>
  );
}

/** Marks an Archipelago slot, a plando, a test setup or a seed for the
 * base game. */
export function ExtrasBadges({ entry }: SeedProps) {
  return (
    <>
      {entry.ap_slot && (
        <TipBadge
          icon={Globe}
          label="Archipelago"
          tip="Your slot of an Archipelago multiworld"
          variant="ap"
        />
      )}
      {entry.plando && (
        <TipBadge
          icon={Pin}
          label="Plando"
          tip="Built with a plando: items pinned to checks"
        />
      )}
      {entry.test && (
        <TipBadge
          icon={FlaskConical}
          label="Test"
          tip="Built with a test setup: a spawn, items or new-game flags"
        />
      )}
      {entry.rescues.length > 0 && (
        <TipBadge
          icon={TriangleAlert}
          label="Black screen"
          tip={`The game brought Link back from a black screen ${entry.rescues.length === 1 ? "once" : `${entry.rescues.length} times`}. Installed, the seed says where, with a link to report it.`}
        />
      )}
      {entry.release === "1.0.0" && (
        <TipBadge
          icon={TriangleAlert}
          label="1.0.0"
          tip="Base game (1.0.0) support is experimental and not verified in game"
        />
      )}
    </>
  );
}
