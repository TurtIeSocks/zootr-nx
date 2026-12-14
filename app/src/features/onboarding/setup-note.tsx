import { ListChecks } from "lucide-react";
import { Callout } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { useConfig } from "@/stores/config";
import { openSetup } from "@/stores/setup";

/** On the Playthroughs page, what a player who left the stepper still
 * lacks (the game dump, or a target), with a way back into its step. */
export function SetupNote() {
  const dump = useConfig((s) => s.config.game !== null);
  const targets = useConfig((s) => s.config.targets.length);

  if (dump && targets > 0) return null;

  return (
    <Callout
      tone="gold"
      icon={ListChecks}
      action={
        <Button
          size="sm"
          variant="secondary"
          onClick={() => openSetup(dump ? 1 : 0)}
        >
          Finish Setting Up
        </Button>
      }
    >
      {dump
        ? "No target yet: it's where the game plays."
        : "No game dump yet: the seeds are made from it."}
    </Callout>
  );
}
