import { TargetFindings } from "@/features/targets/target-findings";
import { useCardFindings } from "@/features/targets/targets-cards";

/** What Check found on a card's target, or nothing before it ran. It
 * subscribes to the card's findings. */
export function CardFindings({ cardKey }: { cardKey: string }) {
  const findings = useCardFindings(cardKey);

  if (!findings) return null;

  return <TargetFindings findings={findings} />;
}
