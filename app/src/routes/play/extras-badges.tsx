import {
  Flag,
  FlaskConical,
  Globe,
  type LucideIcon,
  Pin,
  TriangleAlert,
} from "lucide-react";
import type { Gate, Summary } from "@/bindings";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";

/** Each gate's goal badge: its label before the goal, and its tip. */
const GOALS: Record<Gate, [string, string]> = {
  Bridge: ["Bridge", "What raises the rainbow bridge on this seed"],
  GanonsBossKey: ["Boss Key", "What gives Ganon's Boss Key on this seed"],
  Win: ["Win", "How many Triforce pieces win this seed"],
};

/** Props for {@link ExtrasBadges}. */
interface SeedProps {
  entry: Summary;
}

/** Marks each gate's goal, an Archipelago slot, a plando, a test setup or
 * a seed for the base game. A goal shows as rolled, for Random. */
export function ExtrasBadges({ entry }: SeedProps) {
  return (
    <>
      {entry.goals.map(({ gate, text }) => (
        <TipBadge
          key={gate}
          icon={Flag}
          label={`${GOALS[gate][0]}: ${text}`}
          tip={GOALS[gate][1]}
        />
      ))}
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
