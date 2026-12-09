import { Card } from "@/components/card";
import { Field } from "@/components/field";
import { Segmented } from "@/components/ui/segmented";
import { GameDump } from "@/settings/game-dump";
import { useConfig } from "@/stores/config";
import { useNoDump } from "@/stores/seeds";

const ANSWERS = [
  { id: "yes", label: "Yes" },
  { id: "no", label: "No" },
] as const;

/** Props for {@link GameStep}. */
interface GameStepProps {
  /** Whether to draw the game's own icons from the dump. */
  icons: boolean;
  onIcons: (on: boolean) => void;
}

/** The first step: the game dump, and once it's ready, whether the app
 * uses the game's own icons from it. */
export function GameStep({ icons, onIcons }: GameStepProps) {
  const [game] = useConfig.usePath("config.game");
  const noDump = useNoDump();
  const ready = game !== null && !noDump;
  return (
    <Card title="Choose Your Game Dump">
      <div className="grid gap-4 px-4 pt-2 pb-4">
        <GameDump key={game} />
        {ready && (
          <Field
            label="Use the Game's Own Icons?"
            hint="zootr-nx doesn't include any of the game's art. These are read from your dump, on this computer."
          >
            <Segmented
              aria-label="Game icons"
              options={ANSWERS}
              value={icons ? "yes" : "no"}
              onValueChange={(a) => onIcons(a === "yes")}
            />
          </Field>
        )}
      </div>
    </Card>
  );
}
