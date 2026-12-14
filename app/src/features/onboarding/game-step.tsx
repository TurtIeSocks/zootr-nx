import { Card } from "@/components/card";
import { DumpFields } from "@/features/onboarding/dump-fields";

/** The first step: the game dump, and once it's ready, whether the app
 * uses the game's own icons from it. */
export function GameStep() {
  return (
    <Card title="Choose Your Game Dump">
      <DumpFields />
    </Card>
  );
}
