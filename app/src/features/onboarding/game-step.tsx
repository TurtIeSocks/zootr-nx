import { Card } from "@/components/card";
import { DumpFields } from "@/features/onboarding/dump-fields";

/** Props for {@link GameStep}. */
interface GameStepProps {
  /** Whether to draw the game's own icons from the dump. */
  icons: boolean;
  onIcons: (on: boolean) => void;
}

/** The first step: the game dump, and once it's ready, whether the app
 * uses the game's own icons from it. */
export function GameStep({ icons, onIcons }: GameStepProps) {
  return (
    <Card title="Choose Your Game Dump">
      <DumpFields icons={icons} onIcons={onIcons} />
    </Card>
  );
}
