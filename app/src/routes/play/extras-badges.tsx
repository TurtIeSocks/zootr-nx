import {
  Flag,
  FlaskConical,
  Globe,
  type LucideIcon,
  Pin,
  TriangleAlert,
} from "lucide-react";
import type { Summary } from "@/bindings";
import { Help } from "@/components/help";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { GATE_NAMES } from "@/lib/gates";

/** Props for {@link ExtrasBadges}. */
interface SeedProps {
  entry: Summary;
}

/** Marks a seed's goals, an Archipelago slot, a plando, a test setup or a
 * seed for the base game. The goals sit behind one flag, since a custom one
 * can run long, and each shows as rolled, for Random. */
export function ExtrasBadges({ entry }: SeedProps) {
  return (
    <>
      {entry.goals.length > 0 && (
        <Help
          icon={Flag}
          className="size-5 bg-info-soft text-info-ink hover:text-info-ink focus-visible:text-info-ink"
          topic={{
            title: "Goals",
            body: entry.goals.map(
              ({ gate, text }) => `${GATE_NAMES[gate]}: ${text}`,
            ),
          }}
        />
      )}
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
